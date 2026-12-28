import { Fragment, memo } from 'react'
import { parser, GFM } from '@lezer/markdown'
import { hasCodePadding } from './inline-code'
import { destination, linkAttributes, referenceMap } from './targets'
import { cellsIn, alignment } from './table'

// Chinese sentences often have no spaces around a highlighted quotation or
// final punctuation. Relax the flanking rule for these pairs in replies only.
// Lezer still handles escapes, code, links and combined *** delimiters.
const strong = { resolve: 'StrongEmphasis', mark: 'EmphasisMark' }
const markdown = parser.configure([
  GFM,
  {
    parseInline: [
      {
        name: 'ChineseStrong',
        before: 'Emphasis',
        parse(cx, ch, pos) {
          if (
            ch !== 42 ||
            cx.char(pos + 1) !== 42 ||
            cx.text.includes('***') ||
            !/\p{Script=Han}/u.test(cx.text)
          )
            return -1
          const before = cx.slice(Math.max(cx.offset, pos - 2), pos)
          const after = cx.slice(pos + 2, pos + 4)
          return cx.addDelimiter(
            strong,
            pos,
            pos + 2,
            /^(?:\S| [「『【\p{Script=Han}])/u.test(after),
            /(?:\S|[。！？」』】] )$/u.test(before),
          )
        },
      },
    ],
  },
])

const emphasis = { StrongEmphasis: 'strong', Emphasis: 'em', Strikethrough: 'del' }
const containers = {
  Document: Fragment,
  Blockquote: 'blockquote',
  BulletList: 'ul',
  OrderedList: 'ol',
  ListItem: 'li',
}
const entities = { '&amp;': '&', '&lt;': '<', '&gt;': '>', '&quot;': '"', '&apos;': "'", '&nbsp;': '\u00a0' }

function render(source) {
  const tree = markdown.parse(source)
  const slice = (from, to) => source.slice(from, to)
  const raw = (node) => slice(node.from, node.to)
  const references = referenceMap(tree, slice)

  // Only create elements for known Markdown nodes. HTML stays text and
  // images are links, so a reply cannot run markup or preload remote URLs.
  function link(target, content) {
    if (!target) return content
    const href = linkAttributes(target)['data-href'].trim()
    const external = /^(?:https?:|mailto:)/i.test(href)
    if (!href || (!external && /^[a-z][a-z\d+.-]*:/i.test(href))) return content
    return (
      <a
        href={external ? href : '#'}
        data-href={href}
        data-link-title={target.title}
        title={target.title || href}
        rel="noopener noreferrer"
      >
        {content}
      </a>
    )
  }

  function inline(node, from = node.from, to = node.to, inLink = false) {
    const parts = []
    let pos = from
    for (let part = node.firstChild; part && part.from < to; part = part.nextSibling) {
      if (part.to <= from) continue
      if (part.from > pos) parts.push(slice(pos, part.from))
      parts.push(<Fragment key={part.from}>{span(part, inLink)}</Fragment>)
      pos = part.to
    }
    if (pos < to) parts.push(slice(pos, to))
    return parts
  }

  function span(node, inLink) {
    const { name, firstChild, lastChild } = node
    const Tag = emphasis[name]
    if (Tag) return <Tag>{inline(node, firstChild.to, lastChild.from, inLink)}</Tag>
    switch (name) {
      case 'QuoteMark':
        return null
      case 'HardBreak':
        return <br />
      case 'Escape':
        return raw(node).slice(1)
      case 'Entity': {
        const value = raw(node)
        if (!value.startsWith('&#')) return entities[value] ?? value
        const point = Number(value.slice(2, -1).replace(/^x/i, '0x'))
        return point > 0 && point <= 0x10ffff ? String.fromCodePoint(point) : '�'
      }
      case 'InlineCode': {
        const text = slice(firstChild.to, lastChild.from).replaceAll('\n', ' ')
        return <code>{hasCodePadding(text) ? text.slice(1, -1) : text}</code>
      }
      case 'Link':
      case 'Image': {
        const target = destination(node, slice, references)
        const label = inline(node, firstChild.to, node.getChildren('LinkMark')[1].from, true)
        return inLink ? label : link(target, label.length ? label : target?.href || '图片')
      }
      case 'Autolink':
      case 'URL': {
        const href = name === 'URL' ? raw(node) : raw(node.getChild('URL'))
        return inLink ? href : link({ href }, href)
      }
      default:
        return raw(node)
    }
  }

  function table(node) {
    const columns = raw(node.getChild('TableDelimiter'))
      .trim()
      .replace(/^\||\|$/g, '')
      .split('|')
      .map((s) => alignment(s.trim()))
    function row(part, Cell) {
      const cells = cellsIn(part, columns.length)
      return (
        <tr key={part.from}>
          {columns.map((textAlign, i) => (
            <Cell key={i} style={{ textAlign }}>
              {cells[i].value && inline(cells[i].value)}
            </Cell>
          ))}
        </tr>
      )
    }
    return (
      <div className="reply-table">
        <table>
          <thead>{row(node.firstChild, 'th')}</thead>
          <tbody>{node.getChildren('TableRow').map((part) => row(part, 'td'))}</tbody>
        </table>
      </div>
    )
  }

  function block(node) {
    const { name, firstChild, lastChild } = node
    const Tag = containers[name]
    if (Tag) {
      const children = []
      for (let part = firstChild; part; part = part.nextSibling) {
        if (part.name === 'ListMark' || part.name === 'QuoteMark') continue
        children.push(<Fragment key={part.from}>{block(part)}</Fragment>)
      }
      if (name === 'OrderedList') return <ol start={parseInt(raw(firstChild.firstChild), 10)}>{children}</ol>
      return <Tag>{children}</Tag>
    }
    if (/^(ATX|Setext)Heading/.test(name)) {
      const Heading = 'h' + name.at(-1)
      return (
        <Heading>
          {inline(
            node,
            firstChild.name === 'HeaderMark' && firstChild.from === node.from ? firstChild.to : node.from,
            lastChild.name === 'HeaderMark' && lastChild.from !== node.from ? lastChild.from : node.to,
          )}
        </Heading>
      )
    }
    switch (name) {
      case 'Paragraph':
        return <p>{inline(node)}</p>
      case 'HorizontalRule':
        return <hr />
      case 'Table':
        return table(node)
      case 'Task':
        return (
          <p>
            <input type="checkbox" checked={/x/i.test(raw(firstChild))} disabled />
            {inline(node, firstChild.to)}
          </p>
        )
      case 'CodeBlock':
      case 'FencedCode':
        return (
          <pre>
            <code>{node.getChildren('CodeText').map(raw).join('')}</code>
          </pre>
        )
      case 'LinkReference':
        return null
      default:
        return <p>{raw(node)}</p>
    }
  }
  return block(tree.topNode)
}

// Streaming changes only the active reply. Unrelated editor and composer
// updates can reuse the existing rendered message.
export const AgentMarkdown = memo(function AgentMarkdown({ text }) {
  return <div className="agent-markdown">{render(text)}</div>
})
