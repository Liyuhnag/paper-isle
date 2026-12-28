import { useEffect, useRef, useState } from 'react'
import { createRoot } from 'react-dom/client'
import { createPortal } from 'react-dom'
import { Check, ChevronDown, ChevronUp, Copy, Search } from 'lucide-react'
import { MapMode, StateEffect, StateField } from '@codemirror/state'
import { Decoration, WidgetType } from '@codemirror/view'
import { isolateHistory } from '@codemirror/commands'
import { languageDataProp, StreamLanguage, syntaxHighlighting, syntaxTree } from '@codemirror/language'
import { commonmarkLanguage } from '@codemirror/lang-markdown'
import { javascriptLanguage, typescriptLanguage, jsxLanguage, tsxLanguage } from '@codemirror/lang-javascript'
import { jsonLanguage } from '@codemirror/lang-json'
import { pythonLanguage } from '@codemirror/lang-python'
import { htmlLanguage } from '@codemirror/lang-html'
import { cssLanguage } from '@codemirror/lang-css'
import { yamlLanguage } from '@codemirror/lang-yaml'
import { xmlLanguage } from '@codemirror/lang-xml'
import { cppLanguage } from '@codemirror/lang-cpp'
import { javaLanguage } from '@codemirror/lang-java'
import { goLanguage } from '@codemirror/lang-go'
import { rustLanguage } from '@codemirror/lang-rust'
import { StandardSQL } from '@codemirror/lang-sql'
import { shell } from '@codemirror/legacy-modes/mode/shell'
import { tagHighlighter, tags as t } from '@lezer/highlight'
import { Menu } from './controls'

const languages = [
  { id: '', title: '纯文本', aliases: ['txt', 'text', 'plaintext'] },
  { id: 'js', title: 'JavaScript', language: javascriptLanguage, aliases: ['javascript', 'mjs', 'cjs'] },
  { id: 'ts', title: 'TypeScript', language: typescriptLanguage, aliases: ['typescript'] },
  { id: 'python', title: 'Python', language: pythonLanguage, aliases: ['py', 'python3'] },
  { id: 'json', title: 'JSON', language: jsonLanguage },
  { id: 'bash', title: 'Shell', language: StreamLanguage.define(shell), aliases: ['shell', 'sh', 'zsh'] },
  { id: 'sql', title: 'SQL', language: StandardSQL.language },
  { id: 'html', title: 'HTML', language: htmlLanguage },
  { id: 'css', title: 'CSS', language: cssLanguage },
  { id: 'yaml', title: 'YAML', language: yamlLanguage, aliases: ['yml'] },
  { id: 'xml', title: 'XML', language: xmlLanguage, aliases: ['svg'] },
  { id: 'jsx', title: 'JSX', language: jsxLanguage },
  { id: 'tsx', title: 'TSX', language: tsxLanguage },
  { id: 'java', title: 'Java', language: javaLanguage },
  { id: 'go', title: 'Go', language: goLanguage, aliases: ['golang'] },
  { id: 'rust', title: 'Rust', language: rustLanguage, aliases: ['rs'] },
  { id: 'cpp', title: 'C++', language: cppLanguage, aliases: ['c++'] },
  { id: 'c', title: 'C', language: cppLanguage },
]

export function languageFor(tag) {
  const key = tag.toLowerCase()
  return languages.find((entry) => entry.id === key || entry.aliases?.includes(key))
}

export const codeLanguages = (tag) => languageFor(tag)?.language

// Folds are view state. Map them with the opening fence as surrounding notes change.
const toggleFold = StateEffect.define()
export const codeFolds = StateField.define({
  create: () => new Set(),
  update(previous, tr) {
    let next = previous
    if (previous.size && tr.docChanged) {
      next = new Set()
      for (const pos of previous) {
        const mapped = tr.changes.mapPos(pos, 1, MapMode.TrackAfter)
        if (mapped !== null) next.add(mapped)
      }
    }
    for (const effect of tr.effects) {
      if (!effect.is(toggleFold)) continue
      if (next === previous) next = new Set(previous)
      if (!next.delete(effect.value)) next.add(effect.value)
    }
    return next
  },
})

export const codeHighlighting = syntaxHighlighting(
  tagHighlighter(
    [
      { tag: [t.keyword, t.modifier, t.tagName], class: 'token-keyword' },
      {
        tag: [t.function(t.variableName), t.function(t.propertyName), t.className, t.typeName],
        class: 'token-function',
      },
      { tag: [t.propertyName, t.attributeName, t.special(t.variableName)], class: 'token-property' },
      { tag: [t.string, t.regexp, t.attributeValue, t.character], class: 'token-string' },
      { tag: [t.bool, t.null, t.number, t.atom, t.constant(t.variableName)], class: 'token-value' },
      { tag: [t.comment, t.meta], class: 'token-comment' },
      { tag: [t.operator, t.bracket, t.punctuation], class: 'token-symbol' },
    ],
    { scope: (type) => type.prop(languageDataProp) !== commonmarkLanguage.data },
  ),
)

// Resolve from the current document, since a header survives edits above and inside its block.
export function fenceAt(state, pos) {
  const { doc } = state
  let node = syntaxTree(state).resolve(pos, -1)
  while (node && node.name !== 'FencedCode') node = node.parent
  if (!node || node.parent.name !== 'Document') return null
  const [start, end] = node.getChildren('CodeMark')
  const first = doc.lineAt(start.from)
  const last = end && doc.lineAt(end.from)
  const info = node.getChild('CodeInfo')
  return { first, last, start, info }
}

function headerBlock(view, host) {
  if (!view.contentDOM.contains(host)) return null
  const line = view.state.doc.lineAt(view.posAtDOM(host.closest('.cm-line')))
  return fenceAt(view.state, line.to)
}

export function LanguageOptions({ anchor, current, choose, close }) {
  const [filter, setFilter] = useState('')
  const query = filter.trim().toLowerCase()
  const options = languages.filter(({ title, id, aliases = [] }) =>
    [title.toLowerCase(), id, ...aliases].some((name) => name.includes(query)),
  )
  return (
    <Menu className="language-options" label="代码语言" anchor={anchor} close={close}>
      <label>
        <Search size={15} />
        <input
          data-autofocus
          aria-label="搜索代码语言"
          placeholder="搜索语言"
          value={filter}
          onChange={(e) => setFilter(e.target.value)}
        />
      </label>
      <div className="language-list">
        {options.map((entry) => (
          <button
            key={entry.id}
            role="menuitemradio"
            aria-checked={entry === current}
            onClick={() => choose(entry)}
          >
            {entry.title}
            {entry === current && <Check size={15} />}
          </button>
        ))}
        {!options.length && <div className="no-results">没有匹配的语言</div>}
      </div>
    </Menu>
  )
}

export function toggleCode(view, block, folded) {
  if (!block?.last) return
  const { first, last, start } = block
  const { from, to } = view.state.selection.main
  const inside = from < last.to && to > first.from
  view.dispatch({
    effects: toggleFold.of(start.from),
    selection: !folded && inside ? { anchor: last.to } : undefined,
  })
}

export function setCodeLanguage(view, block, entry) {
  const tag = block?.info ? view.state.sliceDoc(block.info.from, block.info.to).split(/\s/, 1)[0] : ''
  const current = languageFor(tag)
  const folded = block && view.state.field(codeFolds).has(block.start.from)
  if (!block?.last || current === entry) return
  const { start, info, first, last } = block
  const from = info?.from ?? start.to
  const to = from + tag.length
  // Keep any filename, highlight ranges, and the author's original fence.
  const insert = entry.id || (info && info.to > to ? 'text' : '')
  const selection = view.state.selection.main
  const inside = selection.from > first.to && selection.to < last.from
  view.dispatch({
    changes: { from, to, insert },
    selection:
      folded || inside || last.from === first.to + 1
        ? undefined
        : { anchor: first.to + 1 + insert.length - (to - from) },
    annotations: isolateHistory.of('full'),
    userEvent: 'input.codeLanguage',
  })
  if (!folded && last.from > first.to + 1) view.focus()
}

function Header({ view, host, tag, foldedLines }) {
  const [menu, setMenu] = useState(null)
  const [status, setStatus] = useState('')
  const timer = useRef()
  const current = languageFor(tag)
  const title = current?.title || tag
  const folded = foldedLines !== null
  const foldLabel = folded ? '展开代码块' : '折叠代码块'
  function toggle() {
    toggleCode(view, headerBlock(view, host), folded)
  }
  useEffect(() => () => clearTimeout(timer.current), [])
  useEffect(() => {
    if (!menu) return
    const close = () => setMenu(null)
    view.scrollDOM.addEventListener('scroll', close)
    return () => view.scrollDOM.removeEventListener('scroll', close)
  }, [view, menu])
  function choose(entry) {
    setMenu(null)
    setCodeLanguage(view, headerBlock(view, host), entry)
  }
  async function copy() {
    const block = headerBlock(view, host)
    if (!block?.last) return
    const { first, last } = block
    const from = first.to + 1
    const to = Math.max(from, last.from - 1)
    const doc = view.state.doc
    const text = doc.sliceString(from, to)
    let message = '已复制'
    try {
      await navigator.clipboard.writeText(text)
    } catch {
      // Local file viewers may deny clipboard writes. Leave the code selected for manual copy.
      if (!view.contentDOM.contains(host) || doc !== view.state.doc) return
      view.dispatch({
        selection: { anchor: from, head: to },
        effects: folded ? toggleFold.of(block.start.from) : [],
      })
      view.focus()
      message = '已选中，请复制'
    }
    clearTimeout(timer.current)
    setStatus(message)
    timer.current = setTimeout(() => setStatus(''), 1700)
  }
  return (
    <>
      <span className="code-lights" aria-hidden="true">
        <i />
        <i />
        <i />
      </span>
      <button
        type="button"
        className="code-language"
        aria-label={'代码语言，' + title}
        title="切换代码语言"
        aria-expanded={!!menu}
        aria-haspopup="menu"
        onPointerDown={(e) => e.stopPropagation()}
        onClick={(e) => setMenu(menu ? null : { trigger: e.currentTarget })}
      >
        <span>{title}</span>
        <ChevronDown size={13} />
      </button>
      <span className="code-actions">
        {folded && !status && <span className="code-count">{foldedLines} 行</span>}
        <span className="code-status" aria-live="polite">
          {status}
        </span>
        <button type="button" className="code-copy" aria-label="复制代码" title="复制代码" onClick={copy}>
          {status === '已复制' ? <Check size={15} /> : <Copy size={15} />}
        </button>
        <button
          type="button"
          className="code-toggle"
          title={foldLabel}
          aria-label={foldLabel}
          aria-expanded={!folded}
          onClick={toggle}
        >
          {folded ? <ChevronDown size={16} /> : <ChevronUp size={16} />}
        </button>
      </span>
      {menu &&
        createPortal(
          <LanguageOptions anchor={menu} current={current} choose={choose} close={() => setMenu(null)} />,
          host.closest('.workspace'),
        )}
    </>
  )
}

class CodeHeader extends WidgetType {
  constructor(tag, foldedLines = null) {
    super()
    this.tag = tag
    this.foldedLines = foldedLines
  }
  eq(other) {
    return this.tag === other.tag && this.foldedLines === other.foldedLines
  }
  toDOM(view) {
    const host = document.createElement('span')
    host.className = 'code-bar'
    host.headerRoot = createRoot(host)
    this.updateDOM(host, view)
    return host
  }
  updateDOM(host, view) {
    host.headerRoot.render(<Header view={view} host={host} tag={this.tag} foldedLines={this.foldedLines} />)
    return true
  }
  destroy(host) {
    queueMicrotask(() => host.headerRoot.unmount())
  }
}

// Keep the body as normal CodeMirror lines, so selections, history and IME are shared with prose.
export function decorateCode(node, state, current, ranges, atomic) {
  const { doc } = state
  const first = doc.lineAt(node.from)
  const last = doc.lineAt(node.to)
  const fenced = node.name === 'FencedCode'
  const [start, end] = node.getChildren('CodeMark')
  const showBar = fenced && end && node.parent.name === 'Document'
  const begin = first.number + (fenced ? 1 : 0)
  const finish = last.number - (end ? 1 : 0)
  const tag = showBar ? doc.sliceString(start.to, first.to).trim().split(/\s/, 1)[0] : ''
  if (showBar && state.field(codeFolds).has(start.from)) {
    const widget = new CodeHeader(tag, finish - begin + 1)
    const block = Decoration.replace({ widget }).range(first.from, last.to)
    ranges.push(
      Decoration.line({ class: 'code-line code-first code-last code-head code-folded' }).range(first.from),
      block,
    )
    atomic.push(block)
    return
  }
  const digits = Math.max(2, String(finish - begin + 1).length)
  for (let i = first.number; i <= last.number; i++) {
    const line = doc.line(i)
    const attrs = {}
    const classes = ['code-line']
    if (i === first.number) classes.push('code-first')
    if (i === last.number) classes.push('code-last')
    if (i < begin || i > finish) {
      if (showBar && i !== current) {
        const header = i === first.number
        classes.push(header ? 'code-head' : 'code-foot')
        if (!header && finish < begin) classes.push('code-empty')
        const widget = header ? new CodeHeader(tag) : undefined
        ranges.push(Decoration.replace({ widget }).range(line.from, line.to))
      } else classes.push('code-fence')
    } else {
      classes.push('code-body')
      if (i === begin) classes.push('code-start')
      if (i === current) classes.push('code-current')
      if (i === finish && begin === finish && !line.length) classes.push('code-placeholder')
      attrs['data-code-line'] = String(i - begin + 1)
      if (digits > 2) attrs.style = '--code-digits:' + digits
    }
    ranges.push(Decoration.line({ class: classes.join(' '), attributes: attrs }).range(line.from))
  }
}

export function codeKeymap(preview) {
  function atCursor(view) {
    const { state } = view
    const { head, empty } = state.selection.main
    if (!empty || state.field(preview).source) return null
    return fenceAt(state, head)
  }
  // CodeMirror treats folded ranges as atomic. Open one on an edge deletion
  // instead of deleting every hidden line in a single keystroke.
  function openEdge(view, forward) {
    const { state } = view
    const { head, empty } = state.selection.main
    if (!empty || state.field(preview).source || !state.field(codeFolds).size) return false
    const line = state.doc.lineAt(head)
    if (head !== (forward ? line.from : line.to)) return false
    const block = fenceAt(state, line.to)
    if (!block?.last || !state.field(codeFolds).has(block.start.from)) return false
    const { first, last, start } = block
    if (head !== (forward ? first.from : last.to)) return false
    view.dispatch({
      effects: toggleFold.of(start.from),
      selection: { anchor: forward ? first.to + 1 : last.from - 1 },
    })
    return true
  }
  return [
    {
      key: 'Enter',
      run(view) {
        const block = atCursor(view)
        if (!block || block.last || view.state.selection.main.head !== block.first.to) return false
        const { first, start } = block
        const marker = view.state.doc.sliceString(first.from, start.to)
        view.dispatch({
          changes: { from: first.to, insert: '\n\n' + marker },
          selection: { anchor: first.to + 1 },
          scrollIntoView: true,
          userEvent: 'input',
        })
        return true
      },
    },
    {
      key: 'Mod-Enter',
      run(view) {
        const block = atCursor(view)
        if (!block?.last) return false
        const { doc } = view.state
        const after = block.last.to
        const next = after < doc.length && doc.lineAt(after + 1)
        view.dispatch({
          changes: next && !next.length ? undefined : { from: after, insert: '\n' },
          selection: { anchor: after + 1 },
          scrollIntoView: true,
          userEvent: 'input',
        })
        return true
      },
    },
    {
      key: 'Delete',
      run(view) {
        if (openEdge(view, true)) return true
        const block = atCursor(view)
        if (!block?.last || view.state.selection.main.head !== block.last.from - 1) return false
        view.dispatch({ selection: { anchor: block.last.from } })
        return true
      },
    },
    {
      key: 'Backspace',
      run(view) {
        if (openEdge(view, false)) return true
        const block = atCursor(view)
        if (!block?.last || view.state.selection.main.head !== block.first.to + 1) return false
        if (block.last.from !== block.first.to + 2) {
          // Never merge the first line of code into a hidden language tag.
          view.dispatch({ selection: { anchor: block.first.to } })
          return true
        }
        view.dispatch({
          changes: { from: block.first.from, to: block.last.to },
          selection: { anchor: block.first.from },
          userEvent: 'delete.backward',
        })
        return true
      },
    },
  ]
}
