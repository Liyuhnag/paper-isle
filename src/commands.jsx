import { useLayoutEffect, useRef, useState } from 'react'
import { EditorView } from '@codemirror/view'
import { syntaxTree } from '@codemirror/language'
import { isolateHistory } from '@codemirror/commands'
import { formats } from './formats'
import { matchesCommand, triggerSymbol } from './shortcuts'
import { aiActions } from './ai-commands'
import { focusTableHeader } from './table'
import { codeDelimiters } from './inline-code'
import {
  Heading1,
  Heading2,
  Heading3,
  Heading4,
  Heading5,
  Heading6,
  List,
  ListOrdered,
  SquareCheckBig,
  Text,
  Quote,
  Minus,
  Table2,
  Link2,
  Image,
  Code2,
  SquareCode,
  Bold,
  Italic,
  Strikethrough,
  Sparkles,
  WandSparkles,
  PenLine,
  ListFilter,
  CornerDownLeft,
  Search,
  Settings2,
} from 'lucide-react'

// Each command describes one edit. The trigger and filter are replaced in that edit.
const agent = (action, icon, aliases) => ({
  title: aiActions[action].title,
  icon,
  aliases: 'agent ai ' + aliases,
  action,
})
const block = (title, icon, aliases, prefix) => ({ title, icon, aliases, prefix, hint: prefix.trim() })
const snippet = (title, icon, aliases, hint, before, placeholder, after, multiline = false) => ({
  title,
  icon,
  aliases,
  hint,
  before,
  placeholder,
  after,
  multiline,
})
const h = [Heading1, Heading2, Heading3, Heading4, Heading5, Heading6].map((icon, i) => ({
  ...block(
    '一二三四五六'[i] + '级标题',
    icon,
    'h' + (i + 1) + ' heading' + (i + 1) + ' 标题' + (i + 1),
    '#'.repeat(i + 1) + ' ',
  ),
  readings: ['bt' + (i + 1)],
}))
export const markdownCommands = [
  ...h.slice(0, 3),
  block('无序列表', List, 'ul bullet list', '- '),
  block('有序列表', ListOrdered, 'ol numbered list', '1. '),
  block('任务清单', SquareCheckBig, 'todo task checkbox 待办 勾选', '- [ ] '),
  block('引用', Quote, 'quote blockquote', '> '),
  snippet('代码块', SquareCode, 'code block fence', '```', '```\n', '', '\n```', true),
  {
    ...snippet(
      '表格',
      Table2,
      'table',
      '| … |',
      '| ',
      '标题一',
      ' | 标题二 |\n| --- | --- |\n| 内容 | 内容 |',
      true,
    ),
    afterInsert: focusTableHeader,
  },
  { ...snippet('分割线', Minus, 'divider hr 分隔线', '---', '---\n\n', '', '', true), divider: true },
  snippet('链接', Link2, 'link url', '[]()', '[', '链接文字', '](https://)'),
  { ...snippet('图片', Image, 'image photo', '![]()', '![', '图片说明', '](图片路径)'), picture: true },
  snippet('加粗', Bold, 'bold strong', '** **', '**', '文字', '**'),
  snippet('斜体', Italic, 'italic emphasis', '* *', '*', '文字', '*'),
  snippet('删除线', Strikethrough, 'strike', '~~ ~~', '~~', '文字', '~~'),
  {
    ...snippet('行内代码', Code2, 'inline code', '` `', '`', '代码', '`'),
    delimiters: codeDelimiters,
    readings: ['hangneidaima', 'hndm'],
  },
  block('正文', Text, 'paragraph text normal', ''),
  ...h.slice(3),
]
const agentCommands = [
  agent('ask', Sparkles, '提问 对话 ask chat 助手'),
  agent('polish', WandSparkles, 'polish rewrite 改写'),
  agent('summary', ListFilter, 'summary summarize 摘要'),
  agent('continue', PenLine, 'continue write 续写'),
]

const sourceCommands = [
  agentCommands[0],
  agent('explain', ListFilter, 'explain structure 解释'),
  agent('check', SquareCheckBig, 'check 检查'),
]

export function commandList(kind, prefs, type) {
  const base =
    kind === 'markdown'
      ? markdownCommands
      : !type
        ? [...agentCommands, ...sourceCommands.slice(1)]
        : type === 'markdown'
          ? agentCommands
          : sourceCommands
  const custom = prefs.custom
    .filter((item) => item.kind === kind)
    .map((item) => ({
      ...item,
      icon: kind === 'markdown' ? Text : Sparkles,
      action: kind === 'ai' ? 'custom' : undefined,
    }))
  return [...base, ...custom].map((cmd) => ({ ...cmd, shortcut: prefs.aliases[kind + '/' + cmd.title] }))
}

function inCode(state, pos, end = pos) {
  for (let n = syntaxTree(state).resolveInner(pos, -1); n; n = n.parent) {
    if (n.name === 'InlineCode') return end < n.to
    if (pos === end && ['FencedCode', 'CodeBlock', 'URL', 'Link', 'Image'].includes(n.name)) return true
  }
  return false
}

// Until the closing backtick is typed, the parser still sees a plain paragraph.
function pendingCode(state, row, left) {
  const tick = left.lastIndexOf('`')
  if (tick < 0 || left[tick - 1] === '\\') return false
  const token = syntaxTree(state).resolveInner(row.from + tick, 1)
  return token.name !== 'CodeMark' && token.name !== 'Escape'
}

export function commandTrigger(open, type, markdown, ai) {
  const kindOf = (key) => {
    const char = triggerSymbol(key)
    if (char === ai) return 'ai'
    return type === 'markdown' && char === markdown ? 'markdown' : null
  }
  return [
    EditorView.domEventHandlers({
      keydown(event, view) {
        if (event.isComposing || event.keyCode === 229 || event.altKey) return false
        const kind = kindOf(event.key)
        if (!kind) return false
        const { from, to } = view.state.selection.main
        if (from === to && !event.ctrlKey && !event.metaKey) return false
        if (type === 'markdown' && !event.ctrlKey && !event.metaKey && inCode(view.state, from, to))
          return false
        open({ kind, from, to, manual: true, query: '' })
        return true
      },
    }),
    EditorView.updateListener.of((update) => {
      if (!update.docChanged && !update.selectionSet) return
      const { doc, selection } = update.state
      const { from, to } = selection.main
      const typed = update.transactions.some(
        (t) =>
          (t.isUserEvent('input.type') && !t.isUserEvent('input.type.table')) ||
          t.isUserEvent('delete.backward'),
      )
      if (!typed || from !== to || !update.docChanged) return open(null)
      const row = doc.lineAt(from)
      const tail = doc.sliceString(Math.max(row.from, from - 49), from)
      let i = tail.length - 1
      while (i >= 0 && !kindOf(tail[i]) && !/\s/.test(tail[i])) i--
      const kind = i >= 0 && kindOf(tail[i])
      if (!kind) return open(null)
      const start = from - tail.length + i
      const next = {
        kind,
        from: start,
        to,
        query: tail.slice(i + 1),
        typing: update.transactions.some((t) => t.isUserEvent('input.type')),
      }
      // Composition can commit both the trigger and the search text together.
      let inserted = false
      update.changes.iterChangedRanges((_a, _b, begin, end) => {
        if (begin <= start && end > start) inserted = true
      })
      if (!inserted) {
        open((old) => (old && !old.manual && old.from === start && old.kind === kind ? next : null))
        return
      }
      const left = doc.sliceString(row.from, start)
      if (type !== 'markdown') return open(row.to === from && !left.trim() ? next : null)
      // Keep addresses, paths, URLs, code and escaped or repeated punctuation intact.
      if (
        /(?:[a-zA-Z0-9._~:/\\／@＠]|\]\()$/.test(left) ||
        (left && kindOf(left.at(-1))) ||
        inCode(update.state, start) ||
        pendingCode(update.state, row, left)
      )
        return open(null)
      open(next)
    }),
  ]
}

export function applyCommand(view, range, cmd, ask) {
  const { doc } = view.state
  const { from, to, manual } = range
  const selected = manual ? doc.sliceString(from, to) : ''
  const row = doc.lineAt(from)
  const dispatch = (start, end, insert, anchor, head = anchor) =>
    view.dispatch({
      changes: { from: start, to: end, insert },
      selection: { anchor, head },
      annotations: isolateHistory.of('full'),
      scrollIntoView: true,
    })
  if (cmd.action) {
    if (!manual) dispatch(from, to, '', from)
    // Never use the trigger or its filter as the text being discussed.
    const line = view.state.doc.lineAt(from)
    const paragraph = cmd.action === 'polish' && !selected && line.text.trim()
    ask(
      cmd.action,
      paragraph
        ? { from: line.from, to: line.to, point: from, paragraph: true }
        : { from, to: manual ? to : from, point: from },
      cmd.content,
    )
    return
  }
  if (cmd.content) {
    const text = cmd.content.replaceAll('{{选区}}', () => selected)
    dispatch(from, to, text, from + text.length)
  } else if (cmd.prefix !== undefined) {
    const last = doc.lineAt(to)
    const raw = doc.sliceString(row.from, from) + selected + doc.sliceString(to, last.to)
    const prefix = /^(?:#{1,6} |[-*+] (?:\[[ xX]\] )?|\d+\. |> )/
    const content = range.heading
      ? raw
          .replace(/\n {0,3}(?:=+|-+)[ \t]*$/, '')
          .replace(/^ {0,3}#{1,6}[ \t]+/, '')
          .replace(/[ \t]+#+[ \t]*$/, '')
      : raw
    const replacement = content
      .split('\n')
      .map((line, i) => {
        const mark = cmd.prefix === '1. ' ? i + 1 + '. ' : cmd.prefix
        if (mark === '> ') return /^ {0,3}>/.test(line) ? line : mark + line
        return mark + line.replace(prefix, '')
      })
      .join('\n')
    const cursor = Math.max(row.from + cmd.prefix.length, row.from + replacement.length - (last.to - to))
    dispatch(row.from, last.to, replacement, cursor)
  } else {
    // A line of hyphens immediately under a paragraph makes a Setext heading.
    const followsText = cmd.divider && row.number > 1 && doc.line(row.number - 1).text.trim()
    const wrapBefore = cmd.multiline && from > row.from ? '\n\n' : followsText ? '\n' : ''
    const wrapAfter = cmd.multiline && to < doc.lineAt(to).to && !cmd.after.endsWith('\n') ? '\n\n' : ''
    const content = selected || cmd.placeholder
    const { before, after } = cmd.delimiters?.(content) ?? cmd
    const pos = from + wrapBefore.length + before.length
    dispatch(from, to, wrapBefore + before + content + after + wrapAfter, pos, pos + content.length)
    if (cmd.afterInsert?.(view, pos)) return
  }
  view.focus()
}

export function CommandMenu({ type, view, range, close, ask, prefs, settings, picture }) {
  const { kind } = range
  const [filter, setFilter] = useState('')
  const [index, setIndex] = useState(0)
  const menu = useRef(null)
  const input = (range.manual ? filter : range.query).normalize('NFKC').trim().toLowerCase()
  const query = range.manual && input.startsWith(prefs[kind]) ? input.slice(1) : input
  const rows = commandList(kind, prefs, type).filter(
    (cmd) =>
      !prefs.hidden.includes(kind + '/' + cmd.title) &&
      ((kind === 'markdown' && ['markdown', 'md'].includes(query)) ||
        matchesCommand(cmd, query, prefs.pinyin)),
  )
  const exact = rows.findIndex((cmd) => cmd.shortcut === query)
  if (exact > 0) rows.unshift(...rows.splice(exact, 1))
  const label =
    kind === 'markdown' ? 'Markdown 语法' : type === 'markdown' ? 'AI 助手' : 'AI · ' + formats[type].name
  const active = Math.min(index, rows.length - 1)
  function choose(cmd) {
    close(null)
    if (cmd.picture) picture(range)
    else applyCommand(view, range, cmd, ask)
  }
  useLayoutEffect(() => {
    const instant = kind === 'ai' ? prefs.aiInstant : prefs.instant
    if (!instant || exact < 0 || !range.typing || view.composing) return
    // A short alias must not prevent a longer one from being typed.
    if (rows.slice(1).some((cmd) => cmd.shortcut?.startsWith(query))) return
    choose(rows[0])
  }, [range])
  useLayoutEffect(() => {
    setIndex(0)
  }, [query, kind])
  useLayoutEffect(() => {
    const el = menu.current
    const position = () => {
      const root = el.offsetParent
      if (!root || !view.dom.isConnected) return
      const rect = root.getBoundingClientRect()
      const scale = rect.width / root.offsetWidth
      const caret = view.coordsAtPos(range.from) || view.contentDOM.getBoundingClientRect()
      const x = (caret.left - rect.left) / scale
      const y = (caret.top - rect.top) / scale
      const below = (caret.bottom - rect.top) / scale + 7
      const above = y - 7
      const down = root.clientHeight - below
      const upwards = down < (range.manual ? 420 : 370) && above > down
      el.style.maxHeight = Math.max(155, (upwards ? above : down) - 10) + 'px'
      el.style.left = Math.max(10, Math.min(x - 8, root.clientWidth - el.offsetWidth - 10)) + 'px'
      el.style.top =
        Math.max(
          8,
          Math.min(upwards ? above - el.offsetHeight : below, root.clientHeight - el.offsetHeight - 8),
        ) + 'px'
    }
    const frame = requestAnimationFrame(position)
    position()
    const observer = new ResizeObserver(position)
    observer.observe(el)
    observer.observe(view.dom)
    view.scrollDOM.addEventListener('scroll', position)
    return () => {
      cancelAnimationFrame(frame)
      observer.disconnect()
      view.scrollDOM.removeEventListener('scroll', position)
    }
  }, [view, range.from, range.to, kind])
  useLayoutEffect(() => {
    menu.current.querySelector('[aria-selected=true]')?.scrollIntoView({ block: 'nearest' })
  }, [active, query, kind])
  useLayoutEffect(() => {
    function keys(e) {
      if (e.isComposing || e.keyCode === 229 || e.ctrlKey || e.metaKey || e.altKey) return
      if (e.key === 'Escape' || (range.manual && !filter && e.key === 'Backspace')) {
        close(null)
        view.focus()
      } else if (rows.length && ['ArrowUp', 'ArrowDown'].includes(e.key))
        setIndex((active + rows.length + (e.key === 'ArrowDown' ? 1 : -1)) % rows.length)
      else if (rows.length && (e.key === 'Enter' || e.key === 'Tab')) choose(rows[active])
      else return
      e.preventDefault()
      e.stopPropagation()
    }
    const dismiss = (e) => {
      if (!menu.current.contains(e.target)) close(null)
    }
    document.addEventListener('keydown', keys, true)
    document.addEventListener('pointerdown', dismiss, true)
    return () => {
      document.removeEventListener('keydown', keys, true)
      document.removeEventListener('pointerdown', dismiss, true)
    }
  })
  return (
    <div
      className="command-menu"
      ref={menu}
      onMouseDown={(e) => {
        if (e.target.tagName !== 'INPUT') e.preventDefault()
      }}
    >
      {range.manual && (
        <label className="command-search">
          <Search size={15} />
          <input
            aria-label="搜索快捷命令"
            placeholder={prefs.pinyin ? '搜索名称、拼音或首字母' : '搜索快捷命令'}
            autoFocus
            value={filter}
            onChange={(e) => setFilter(e.target.value)}
          />
        </label>
      )}
      <div className="command-title">
        <kbd>{prefs[kind]}</kbd>
        {label}
        <div className="fill" />
        {!range.manual && !query && prefs.pinyin && <span>支持拼音检索</span>}
        <button title="快捷命令设置" aria-label="快捷命令设置" onClick={settings}>
          <Settings2 size={15} />
        </button>
      </div>
      <div className="command-rows" role="listbox" aria-label={label}>
        {rows.map((cmd, i) => (
          <button
            key={cmd.title}
            role="option"
            aria-label={cmd.title}
            aria-selected={i === active}
            className={cmd.action ? 'agent-command' : ''}
            onMouseMove={() => setIndex(i)}
            onClick={() => choose(cmd)}
          >
            <cmd.icon size={17} />
            <span>{cmd.title}</span>
            {cmd.shortcut && (
              <kbd className="command-alias">
                {prefs[kind]}
                {cmd.shortcut}
              </kbd>
            )}
            <div className="fill" />
            {i === active ? <CornerDownLeft size={14} /> : <kbd>{cmd.hint}</kbd>}
          </button>
        ))}
        {!rows.length && <div className="no-results">没有匹配的命令</div>}
      </div>
      <div className="command-help">
        <span>↑ ↓ 选择</span>
        <span>↵ 确认</span>
        <span>esc 退出</span>
      </div>
    </div>
  )
}
