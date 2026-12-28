import { syntaxTree, ensureSyntaxTree, foldEffect, unfoldEffect, foldedRanges } from '@codemirror/language'
import { isolateHistory } from '@codemirror/commands'
import { parser, GFM } from '@lezer/markdown'
import { outline } from './structured'
import { destination, referenceMap } from './targets'
import { codeDelimiters } from './inline-code'

const markdown = parser.configure(GFM)
const heading = /^(ATX|Setext)Heading/
const fenced = (name) => name === 'FencedCode' || name === 'CodeBlock'

export function replaceRange(view, range, insert, start = insert.length, end = start) {
  view.dispatch({
    changes: { from: range.from, to: range.to, insert },
    selection: { anchor: range.from + start, head: range.from + end },
    annotations: isolateHistory.of('full'),
    userEvent: 'input.context',
  })
  view.focus()
}

// Preserve code literals and link labels. Only remove Markdown syntax that
// the parser identified, never '*' or '_' in ordinary prose or code.
export function plainText(text) {
  const spans = []
  markdown.parse(text).iterate({
    enter(part) {
      const { name, from, to, node } = part
      if (name === 'Link' || name === 'Image') {
        spans.push([from, node.firstChild.to], [node.getChildren('LinkMark')[1].from, to])
      } else if (name === 'FencedCode') {
        const code = node.getChildren('CodeText')
        spans.push([from, code[0]?.from ?? to], [code.at(-1)?.to ?? to, to])
        return false
      } else if (name === 'Escape') spans.push([from, from + 1])
      else if (['HeaderMark', 'ListMark', 'TaskMarker', 'QuoteMark'].includes(name))
        spans.push([from, to + (text[to] === ' ' ? 1 : 0)])
      else if (['StrikethroughMark', 'EmphasisMark', 'CodeMark', 'LinkMark'].includes(name))
        spans.push([from, to])
    },
  })
  let offset = 0
  const parts = []
  for (const [from, to] of spans.sort((a, b) => a[0] - b[0])) {
    if (from > offset) parts.push(text.slice(offset, from))
    offset = Math.max(offset, to)
  }
  return parts.join('') + text.slice(offset)
}

function ancestor(node, test) {
  for (let n = node; n; n = n.parent) if (test(n.name)) return n
}

// Resolve against the outer Markdown tree even inside a highlighted code
// fence, whose inner tree may belong to JavaScript, Python, etc.
export function describeTarget(state, point, type) {
  const doc = state.doc
  const line = doc.lineAt(point)
  const row = { from: line.from, to: line.to }
  if (type !== 'markdown') return { block: row }
  const tree = ensureSyntaxTree(state, line.to, 50) || syntaxTree(state)
  const node = tree.resolve(point, point === line.to ? -1 : 1)
  const atom = ancestor(node, (n) => ['Image', 'Link', 'Autolink', 'URL'].includes(n))
  let link
  if (atom) {
    const n = ancestor(atom, (name) => name === 'Image' || name === 'Link' || name === 'Autolink') || atom
    const slice = (from, to) => doc.sliceString(from, to)
    const dest =
      n.name === 'URL'
        ? { href: slice(n.from, n.to) }
        : destination(n, slice, n.getChild('URL') ? null : referenceMap(tree, slice))
    if (dest) {
      const marks = n.getChildren('LinkMark')
      link = {
        ...dest,
        from: n.from,
        to: n.to,
        image: n.name === 'Image',
        label: marks.length >= 2 ? slice(marks[0].to, marks[1].from) : dest.href,
      }
    }
  }
  const code = ancestor(node, fenced)
  let snippet
  if (code) {
    const [start, end] = code.getChildren('CodeMark')
    const from = start ? Math.min(doc.lineAt(start.from).to + 1, doc.length) : code.from
    const to = end ? Math.max(from, doc.lineAt(end.from).from - 1) : code.to
    snippet = { from, to, fence: start && end && code.parent.name === 'Document' ? start.from : null }
  }
  const head = ancestor(node, (n) => heading.test(n))
  const section = sectionAt(doc, point)
  if (head && section) section.headerEnd = doc.lineAt(head.to).to
  return { block: blockRange(doc, node, row), heading: !!head, section, link, snippet }
}

function blockRange(doc, node, fallback) {
  const block =
    ancestor(node, (n) => n === 'ListItem') ||
    ancestor(node, (n) => n === 'Blockquote') ||
    ancestor(node, (n) => heading.test(n) || n === 'Paragraph' || fenced(n) || n === 'Table')
  return block ? { from: doc.lineAt(block.from).from, to: doc.lineAt(block.to).to } : fallback
}

export function sectionAt(doc, point) {
  const headings = outline(doc.toString(), 'markdown')
  const index = headings.findLastIndex((h) => h.index <= point)
  if (index < 0) return null
  const h = headings[index]
  const next = headings.slice(index + 1).find((item) => item.depth <= h.depth)
  let to = next ? next.index - 1 : doc.length
  while (to > h.index && !doc.lineAt(to).text.trim()) to = doc.lineAt(to).from - 1
  return { from: h.index, to, label: h.label }
}

export function quoteText(file, doc, range, section) {
  const first = doc.lineAt(range.from).number
  const last = doc.lineAt(Math.max(range.from, range.to - 1)).number
  const lines = first === last ? first : first + '–' + last
  return [
    doc
      .sliceString(range.from, range.to)
      .split('\n')
      .map((line) => '> ' + line)
      .join('\n'),
    '',
    '来源：' + file.path,
    ...(section ? ['章节：' + section.label] : []),
    '位置：第 ' + lines + ' 行',
  ].join('\n')
}

export function chapterFold(view, section) {
  const from = section.headerEnd ?? view.state.doc.lineAt(section.from).to
  const to = section.to
  if (to <= from) return null
  let folded = false
  foldedRanges(view.state).between(from, from, (a, b) => {
    if (a === from && b === to) folded = true
  })
  return {
    folded,
    toggle() {
      view.dispatch({
        selection: { anchor: section.from },
        effects: (folded ? unfoldEffect : foldEffect).of({ from, to }),
      })
      view.focus()
    },
  }
}

// A mouse selection in the live preview can start just after a hidden
// opening mark or stop just before a hidden closing mark. Include only
// complete inline constructs, never unselected visible text.
export function markdownRange(state, range) {
  let { from, to } = range
  const tree = syntaxTree(state)
  for (const node of [tree.resolve(from, 1), tree.resolve(to, -1)]) {
    for (let part = node; part; part = part.parent) {
      if (
        !['StrongEmphasis', 'Emphasis', 'Strikethrough', 'InlineCode', 'Link', 'Autolink'].includes(part.name)
      )
        continue
      const close = part.name === 'Link' ? part.getChildren('LinkMark')[1] : part.lastChild
      if (from <= part.firstChild.to && to >= close.from) {
        from = Math.min(from, part.from)
        to = Math.max(to, part.to)
      }
    }
  }
  return { from, to }
}

export function formatRange(view, range, marker) {
  const { state } = view
  if (!marker) {
    const whole = markdownRange(state, range)
    const plain = plainText(state.sliceDoc(whole.from, whole.to))
    return replaceRange(view, whole, plain, 0, plain.length)
  }
  const tags = { '*': 'Emphasis', '**': 'StrongEmphasis', '~~': 'Strikethrough', '`': 'InlineCode' }
  for (let node = syntaxTree(state).resolve(range.from, 1); node; node = node.parent) {
    if (node.name !== tags[marker]) continue
    const start = node.firstChild.to,
      end = node.lastChild.from
    if ((range.from === node.from || range.from === start) && (range.to === node.to || range.to === end)) {
      const inner = state.sliceDoc(start, end)
      return replaceRange(view, node, inner, 0, inner.length)
    }
  }
  const text = state.sliceDoc(range.from, range.to)
  const { before, after } = marker === '`' ? codeDelimiters(text) : { before: marker, after: marker }
  replaceRange(view, range, before + text + after, before.length, before.length + text.length)
}

export function neighbor(state, block, direction, type) {
  const doc = state.doc
  let line = doc.lineAt(direction < 0 ? block.from : block.to).number + direction
  while (line >= 1 && line <= doc.lines) {
    const row = doc.line(line)
    if (row.text.trim()) {
      const other =
        type === 'markdown'
          ? blockRange(doc, syntaxTree(state).resolve(row.from + row.text.search(/\S/), 1), row)
          : row
      if (direction < 0 ? other.to < block.from : other.from > block.to) return other
      return null
    }
    line += direction
  }
  return null
}

export function moveBlock(view, block, other) {
  const doc = view.state.doc
  const [a, b] = block.from < other.from ? [block, other] : [other, block]
  const first = doc.sliceString(a.from, a.to)
  const gap = doc.sliceString(a.to, b.from)
  const second = doc.sliceString(b.from, b.to)
  replaceRange(
    view,
    { from: a.from, to: b.to },
    second + gap + first,
    block === b ? 0 : second.length + gap.length,
  )
}

export function deleteBlock(view, block) {
  const { doc } = view.state
  let { from, to } = block
  if (to < doc.length) {
    to++
    if (to < doc.length && !doc.lineAt(to).length) to++
  } else if (from > 0) {
    from--
    if (from > 0 && !doc.lineAt(from).length) from--
  }
  replaceRange(view, { from, to }, '')
}
