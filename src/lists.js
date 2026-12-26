import { Decoration, WidgetType } from '@codemirror/view'
import { syntaxTree } from '@codemirror/language'
import { isolateHistory } from '@codemirror/commands'

class Marker extends WidgetType {
  constructor(kind, label, offset) {
    super()
    this.kind = kind
    this.label = label
    this.offset = offset
  }
  eq(other) {
    return this.kind === other.kind && this.label === other.label && this.offset === other.offset
  }
  toDOM(view) {
    const marker = document.createElement('span')
    marker.className = 'list-marker ' + this.kind
    if (this.kind !== 'task') {
      if (this.label) {
        const text = document.createElement('span')
        text.textContent = this.label
        marker.append(text)
      }
      marker.setAttribute('aria-hidden', 'true')
      return marker
    }
    const box = document.createElement('input')
    box.type = 'checkbox'
    box.checked = this.label
    box.tabIndex = -1
    box.setAttribute('aria-label', '切换完成状态')
    box.onmousedown = (event) => event.preventDefault()
    box.onchange = () => {
      const row = view.state.doc.lineAt(view.posAtDOM(marker))
      const from = row.from + this.offset
      if (!/^\[[ xX]\]$/.test(view.state.sliceDoc(from - 1, from + 2))) return
      view.dispatch({
        changes: { from, to: from + 1, insert: box.checked ? 'x' : ' ' },
        annotations: isolateHistory.of('full'),
        userEvent: 'input.task',
      })
      view.focus()
      if (!matchMedia('(prefers-reduced-motion: reduce)').matches) {
        const line = view.domAtPos(row.to).node
        const element = (line.nodeType === 1 ? line : line.parentElement)?.closest('.cm-line')
        element
          ?.querySelector('.task input')
          ?.animate([{ transform: 'scale(0.8)' }, { transform: 'scale(1.18)' }, { transform: 'scale(1)' }], {
            duration: 260,
            easing: 'ease-out',
          })
      }
    }
    marker.append(box)
    return marker
  }
  ignoreEvent() {
    return this.kind === 'task'
  }
}

// Calculate the visible sequence from the parsed list, so repeated "1." markers
// work like Markdown and the user's numbering on disk remains untouched.
export function listRenderer(state, current, ranges, replace, mark) {
  const { doc } = state
  const stack = []
  const seen = new Set()
  function enter(node) {
    if (node.name === 'BulletList' || node.name === 'OrderedList') {
      const ordered = node.name === 'OrderedList'
      const parent = stack.at(-1)
      const prefix = ordered && parent?.ordered ? parent.label + '.' : ''
      const first = ordered ? parseInt(state.sliceDoc(node.from, Math.min(node.to, node.from + 10)), 10) : 0
      const last = ordered ? first + node.node.getChildren('ListItem').length - 1 : 0
      stack.push({ ordered, prefix, next: first, width: (prefix + last).length })
    }
    if (node.name !== 'ListMark' || !stack.length) return
    const level = stack.at(-1)
    level.label = level.ordered ? level.prefix + level.next++ : ''
    const row = doc.lineAt(node.from)
    if (seen.has(row.number)) return
    seen.add(row.number)
    const marker = node.node.parent.getChild('Task')?.getChild('TaskMarker')
    const end = marker?.to ?? node.to
    const content = end + state.sliceDoc(end, row.to).match(/^[ \t]*/)[0].length
    const depth = stack.length - 1
    const quoted = row.text.slice(0, node.from - row.from).match(/^(?: {0,3}>[ \t]?)+/)
    const start = row.from + (quoted?.[0].length ?? 0)
    if (start > node.from || /\S/.test(state.sliceDoc(start, node.from))) return
    if (row.number === current) {
      mark(node.from, end, 'syntax')
      return
    }
    const kind = marker ? 'task' : level.ordered ? 'ordinal' : 'bullet'
    const label = marker ? state.sliceDoc(marker.from + 1, marker.from + 2) !== ' ' : level.label
    const width = kind === 'ordinal' ? Math.max(1.94, level.width * 0.53 + 1.19) : marker ? 1.6 : 1.32
    ranges.push(
      Decoration.line({
        class: 'md-list list-' + kind + (marker && label ? ' task-done' : ''),
        attributes: {
          'data-depth': String(depth + 1),
          'data-shape': ['disc', 'ring', 'square'][depth % 3],
          style: '--list-level:' + depth + ';--marker-width:' + width + 'em',
        },
      }).range(row.from),
    )
    replace(start, content, new Marker(kind, label, marker ? marker.from + 1 - row.from : 0))
    if (marker && label) mark(content, row.to, 'completed')
  }
  function leave(node) {
    if (node.name === 'BulletList' || node.name === 'OrderedList') stack.pop()
  }
  return { enter, leave }
}

// Indent a complete item (including descendants) by the space occupied by
// its parent's marker. In particular, "10. " needs four columns, not two.
export function indentList(view, outdent) {
  const { state } = view
  const { doc, selection } = state
  if (!selection.main.empty || selection.ranges.length !== 1) return false
  const row = doc.lineAt(selection.main.head)
  const prefix = row.text.match(/^([ \t]*)([-+*]|\d+[.)])([ \t]+)/)
  if (!prefix) return false
  let item = syntaxTree(state).resolveInner(row.from + prefix[1].length + 1, -1)
  while (item && item.name !== 'ListItem') item = item.parent
  if (!item) return false
  const parent = outdent ? item.parent.parent : item.prevSibling
  if (parent?.name !== 'ListItem') return true
  const lead = doc.lineAt(parent.from).text.match(/^([ \t]*)([-+*]|\d+[.)])[ \t]+/)
  if (!lead) return false
  const nextIndent = outdent ? lead[1] : lead[0].replace(/\S/g, ' ')
  const changes = []
  for (let i = row.number; i <= doc.lineAt(item.to).number; i++) {
    const child = doc.line(i)
    if (child.text.trim() && child.text.startsWith(prefix[1]))
      changes.push({ from: child.from, to: child.from + prefix[1].length, insert: nextIndent })
  }
  view.dispatch({ changes, userEvent: 'input.indent', scrollIntoView: true })
  return true
}
