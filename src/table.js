import { destination, linkAttributes } from './targets'
import { WidgetType } from '@codemirror/view'
import { isolateHistory, redo, undo } from '@codemirror/commands'
import { addHandles, applyWidths, columnWidthEffects, removeHandles } from './table-widths'
import { hasCodePadding } from './inline-code'

// Let the Markdown parser distinguish separators from escaped pipes and empty cells.
export function cellsIn(row, width) {
  const cells = []
  let start = row.from
  let value = null
  for (let part = row.firstChild; part; part = part.nextSibling) {
    if (part.name === 'TableCell') value = part
    if (part.name !== 'TableDelimiter') continue
    if (part.from !== row.from) {
      const blank = start + Math.ceil((part.from - start) / 2)
      const after = !value && part.from - start === 1 ? ' ' : ''
      cells.push({ value, from: value?.from ?? blank, to: value?.to ?? blank, after })
    }
    value = null
    start = part.to
  }
  if (value) cells.push({ value, from: value.from, to: value.to })
  // GFM pads short rows. Materialize missing separators only when that cell is edited.
  const trailing = row.lastChild?.name === 'TableDelimiter'
  let before = trailing ? ' ' : ' | '
  while (cells.length < width) {
    cells.push({ from: row.to, to: row.to, before, after: trailing ? ' |' : '' })
    before += '| '
  }
  return cells
}

const inline = new Map([
  ['StrongEmphasis', 'strong'],
  ['Emphasis', 'em'],
  ['Strikethrough', 'del'],
  ['InlineCode', 'code'],
  ['Link', 'span'],
])
const markers = new WeakMap()
function renderCell(parent, node, slice) {
  const visible = (from, to) => slice(from, to).replaceAll('\\|', '|')
  let pos = node.from
  for (let part = node.firstChild; part; part = part.nextSibling) {
    if (part.from > pos) parent.append(visible(pos, part.from))
    const tag = inline.get(part.name)
    if (tag) {
      const span = document.createElement(tag)
      span.className = part.name === 'Link' ? 'link' : part.name
      if (part.name === 'Link') {
        const link = destination(part, slice)
        if (link)
          for (const [key, value] of Object.entries(linkAttributes(link))) span.setAttribute(key, value)
      }
      const close = part.name === 'Link' ? part.getChildren('LinkMark')[1] : part.lastChild
      const start = part.firstChild.to
      const pad = tag === 'code' && hasCodePadding(slice(start, close.from)) ? 1 : 0
      markers.set(span, [slice(part.from, start + pad), slice(close.from - pad, part.to)])
      if (tag === 'code') span.textContent = visible(start + pad, close.from - pad)
      else renderCell(span, part, slice)
      parent.append(span)
    } else if (part.name === 'Escape') {
      parent.append(slice(part.from + 1, part.to))
    } else if (part.name === 'LinkMark' && part.from !== node.from) {
      return
    } else if (!part.name.endsWith('Mark')) {
      parent.append(visible(part.from, part.to))
    }
    pos = part.to
  }
  if (pos < node.to) parent.append(visible(pos, node.to))
}

function markdown(node) {
  if (node.nodeType === Node.TEXT_NODE)
    return node.data
      .replaceAll('\u00a0', ' ')
      .replace(/[\r\n]+/g, ' ')
      .replace(/[\\|]/g, '\\$&')
  const content = Array.from(node.childNodes, markdown).join('')
  const marks = markers.get(node)
  return content && marks ? marks[0] + content + marks[1] : content
}

function selectCell(cell) {
  cell.focus()
  const range = document.createRange()
  range.selectNodeContents(cell)
  const selection = window.getSelection()
  selection.removeAllRanges()
  selection.addRange(range)
}

function locationOf(view, cell) {
  const wrap = cell.closest('.md-table-scroll')
  return {
    start: view.posAtDOM(wrap),
    row: cell.parentNode.rowIndex,
    column: cell.cellIndex,
    scrollLeft: wrap.scrollLeft,
  }
}

function focusAt(view, { start, row, column, scrollLeft }) {
  for (const wrap of view.contentDOM.querySelectorAll('.md-table-scroll')) {
    if (view.posAtDOM(wrap) !== start) continue
    const rows = wrap.firstChild.rows
    const cells = rows[Math.min(row, rows.length - 1)].cells
    const cell = cells[Math.min(column, cells.length - 1)]
    wrap.scrollLeft = scrollLeft
    selectCell(cell)
    cell.scrollIntoView({ block: 'nearest', inline: 'nearest' })
    return true
  }
  return false
}

function restoreHistory(view, cell, command) {
  const location = locationOf(view, cell)
  cell.blur()
  command(view)
  if (cell.isConnected) selectCell(cell)
  else if (!focusAt(view, location)) view.focus()
}

export function focusTableHeader(view, pos) {
  const start = view.state.doc.lineAt(pos).from
  if (!focusAt(view, { start, row: 0, column: 0, scrollLeft: 0 })) return false
  view.dispatch({ selection: { anchor: pos } })
  return true
}

export function changeTable(view, cell, action) {
  if (!view.contentDOM.contains(cell)) return
  const location = locationOf(view, cell)
  const { start, row, column } = location
  const width = cell.parentNode.cells.length
  const { node, base, source } = cellData.get(cell).table
  const delimiter = node.getChild('TableDelimiter')
  const body = node.getChildren('TableRow')
  // The widget can be reused after unrelated edits above it. Translate its parsed offsets.
  const at = (pos) => start + pos - base
  const raw = (part) => source.slice(part.from - base, part.to - base)
  let changes
  let effects
  if (action.startsWith('align-')) {
    let index = 0
    const markers = { 'align-left': ':---', 'align-center': ':---:', 'align-right': '---:' }
    const insert = raw(delimiter).replace(/:?-+:?/g, (part) => (index++ === column ? markers[action] : part))
    changes = { from: at(delimiter.from), to: at(delimiter.to), insert }
  } else if (action === 'ascending' || action === 'descending') {
    const collator = new Intl.Collator('zh-CN', { numeric: true, sensitivity: 'base' })
    const rows = cell.closest('table').rows
    const sorted = body.map((part, i) => ({
      text: raw(part),
      value: rows[i + 1].cells[column].textContent.trim(),
      index: i + 1,
    }))
    const direction = action === 'ascending' ? 1 : -1
    sorted.sort((a, b) => direction * collator.compare(a.value, b.value))
    // Move the complete source row, retaining escapes, inline markup and spacing.
    changes = body.map((part, i) => ({ from: at(part.from), to: at(part.to), insert: sorted[i].text }))
    if (row) location.row = sorted.findIndex((item) => item.index === row) + 1
  } else if (action === 'above' || action === 'below' || action === 'deleteRow') {
    const index = action === 'below' ? row + 1 : row
    if (!index) return
    const previous = index === 1 ? delimiter : body[index - 2]
    const from = at(previous.to)
    if (action === 'deleteRow') {
      changes = { from, to: at(body[row - 1].to) }
    } else {
      const prefix = view.state.doc.lineAt(at(delimiter.from))
      const indent = prefix.text.slice(0, at(delimiter.from) - prefix.from)
      changes = { from, insert: '\n' + indent + '|' + '  |'.repeat(width) }
      location.row = index
    }
  } else {
    const remove = action === 'deleteColumn'
    if (remove && width === 1) return
    const index = action === 'right' ? column + 1 : column
    location.column = index
    // Only the alignment line is plain pipe-separated text. Other rows can contain
    // escaped pipes, code, links and empty cells. Keep the original inline Markdown.
    changes = [node.firstChild, delimiter, ...body].map((line) => {
      const fields =
        line === delimiter
          ? raw(line)
              .trim()
              .replace(/^\||\|$/g, '')
              .split('|')
              .map((marker) => marker.trim())
          : cellsIn(line, width).map(({ value }) => (value ? raw(value) : ''))
      if (remove) fields.splice(index, 1)
      else fields.splice(index, 0, line === delimiter ? '---' : '')
      return { from: at(line.from), to: at(line.to), insert: '| ' + fields.join(' | ') + ' |' }
    })
    effects = columnWidthEffects(view, start, index, remove, changes)
  }
  view.dispatch({
    changes,
    effects,
    selection: { anchor: start },
    annotations: isolateHistory.of('full'),
    userEvent: 'input.table',
  })
  if (!focusAt(view, location)) view.focus()
}

function navigate(view, wrap, cell, event) {
  const { key, shiftKey } = event
  if (event.isComposing || event.keyCode === 229) return
  if (event.ctrlKey || event.metaKey) {
    const mod = key.toLowerCase()
    if (mod === 'a') selectCell(cell)
    else if (mod === 'z' || mod === 'y') restoreHistory(view, cell, mod === 'y' || shiftKey ? redo : undo)
    else return
  } else if (key === 'Escape') {
    cell.blur()
    window.getSelection().removeAllRanges()
  } else if (key === 'Tab' || key === 'Enter') {
    const table = cell.closest('table')
    const width = table.rows[0].cells.length
    const step = (key === 'Tab' ? 1 : width) * (shiftKey ? -1 : 1)
    const index = cell.parentNode.rowIndex * width + cell.cellIndex + step
    const next = table.rows[Math.floor(index / width)]?.cells[index % width]
    if (next) selectCell(next)
    else {
      const doc = view.state.doc
      const start = doc.lineAt(view.posAtDOM(wrap)).number
      const line = shiftKey ? start - 1 : start + table.rows.length + 1
      if (line >= 1 && line <= doc.lines) {
        view.dispatch({ selection: { anchor: doc.line(line).from }, scrollIntoView: true })
        view.focus()
      } else if (key === 'Enter' && !shiftKey) {
        view.dispatch({
          changes: { from: doc.length, insert: '\n\n' },
          selection: { anchor: doc.length + 2 },
          scrollIntoView: true,
        })
        view.focus()
      } else cell.blur()
    }
  } else return
  event.preventDefault()
}

const cellData = new WeakMap()
function editableCell(view, wrap, cell) {
  cell.contentEditable = 'plaintext-only'
  cell.spellcheck = false
  cell.tabIndex = 0
  let edit
  cell.onkeydown = (event) => navigate(view, wrap, cell, event)
  cell.onbeforeinput = (event) => {
    if (event.inputType === 'insertParagraph' || event.inputType === 'insertLineBreak') event.preventDefault()
    if (event.inputType === 'historyUndo' || event.inputType === 'historyRedo') {
      event.preventDefault()
      restoreHistory(view, cell, event.inputType === 'historyUndo' ? undo : redo)
    }
  }
  cell.onfocus = () => {
    // Selecting all and typing may replace the surrounding rich-text element.
    const outer = cell.childNodes.length === 1 && markers.get(cell.firstChild)
    edit = { ...cellData.get(cell), outer, first: true }
  }
  cell.oninput = () => {
    if (!edit) return
    let text = markdown(cell)
    if (text && edit.outer && !cell.firstElementChild) text = edit.outer[0] + text + edit.outer[1]
    let { from, to, before = '', after = '' } = edit
    // Without an outer pipe an empty edge loses a column, and a leading "#" can start a heading.
    if (edit.openLeft && (!text || /^(?:\s|[<>]|~{3}|`{3}|(?:#{1,6}|[+*-]|\d+[.)])(?:\s|$))/.test(text)))
      before = '| '
    if (edit.openRight && !text.trim()) after = ' |'
    const insert = before + text + after
    const base = view.posAtDOM(wrap)
    const first = edit.first
    edit.to = from + insert.length
    edit.first = false
    view.dispatch({
      changes: { from: base + from, to: base + to, insert },
      selection: { anchor: base + from + before.length + text.length },
      userEvent: 'input.type.table',
      annotations: first ? isolateHistory.of('before') : undefined,
    })
  }
  cell.onblur = () => {
    if (edit && !edit.first) cellData.get(cell).draw()
    edit = null
  }
}

export function alignment(marker) {
  if (!marker.endsWith(':')) return 'left'
  return marker.startsWith(':') ? 'center' : 'right'
}

export class TablePreview extends WidgetType {
  constructor(node, doc, widths) {
    super()
    this.node = node
    this.widths = widths
    this.base = doc.lineAt(node.from).from
    this.source = doc.sliceString(this.base, node.to)
  }
  eq(other) {
    return this.source === other.source && this.widths === other.widths
  }
  toDOM(view) {
    const wrap = document.createElement('div')
    wrap.className = 'md-table-scroll'
    const table = document.createElement('table')
    table.className = 'md-table'
    wrap.append(table)
    table.createTHead()
    table.createTBody()
    this.updateDOM(wrap, view)
    return wrap
  }
  destroy(wrap) {
    removeHandles(wrap)
  }
  updateDOM(wrap, view, previousWidget) {
    // Keep the editing host and its native selection alive through document changes, including IME.
    const table = wrap.firstChild
    const slice = (from, to) => this.source.slice(from - this.base, to - this.base)
    const delimiter = this.node.getChild('TableDelimiter')
    const alignments = slice(delimiter.from, delimiter.to)
      .trim()
      .replace(/^\||\|$/g, '')
      .split('|')
      .map((marker) => alignment(marker.trim()))
    const rows = [this.node.firstChild, ...this.node.getChildren('TableRow')]
    if (
      table.rows.length &&
      (rows.length !== table.rows.length || alignments.length !== table.rows[0].cells.length)
    )
      return false
    rows.forEach((row, r) => {
      const tr = table.rows[r] || (r ? table.tBodies[0] : table.tHead).insertRow()
      const cells = cellsIn(row, alignments.length)
      alignments.forEach((align, i) => {
        let cell = tr.cells[i]
        if (!cell) {
          cell = document.createElement(r ? 'td' : 'th')
          if (!r) cell.scope = 'col'
          editableCell(view, wrap, cell)
          tr.append(cell)
        }
        cell.style.textAlign = align
        const { value, from, to, before, after } = cells[i]
        const previous = cellData.get(cell)
        const data = {
          table: this,
          from: from - this.base,
          to: to - this.base,
          before,
          after,
          openLeft: value && !value.prevSibling,
          openRight: value && !value.nextSibling,
          raw: slice(from, to),
          draw() {
            cell.replaceChildren()
            if (value) renderCell(cell, value, slice)
          },
        }
        cellData.set(cell, data)
        if (document.activeElement !== cell && previous?.raw !== data.raw) data.draw()
      })
    })
    if (!previousWidget) addHandles(view, wrap)
    if (!previousWidget || this.widths !== previousWidget.widths) applyWidths(wrap, this.widths)
    return true
  }
}
