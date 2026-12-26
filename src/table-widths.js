import { MapMode, StateEffect, StateField } from '@codemirror/state'
import { invertedEffects, isolateHistory, redo, undo } from '@codemirror/commands'

// The newline after a header survives edits to any cell, including the first and
// last cells of a table without outer pipes. Keep these positions local to the note.
const setWidths = StateEffect.define()
function remap(widths, changes) {
  if (!widths.size || changes.empty) return widths
  const result = new Map()
  for (const [pos, sizes] of widths) {
    const next = changes.mapPos(pos, 1, MapMode.TrackAfter)
    if (next !== null) result.set(next, sizes)
  }
  return result
}

export const tableWidths = StateField.define({
  create: () => new Map(),
  update(previous, tr) {
    const change = tr.effects.find((effect) => effect.is(setWidths))
    return change ? change.value : remap(previous, tr.changes)
  },
  provide: (field) =>
    invertedEffects.of((tr) => {
      const previous = tr.startState.field(field)
      if (
        tr.effects.some((effect) => effect.is(setWidths)) ||
        (tr.docChanged && previous.size > tr.state.field(field).size)
      )
        return [setWidths.of(previous)]
      return []
    }),
})

const total = (sizes) => sizes.reduce((sum, value) => sum + value, 0)

export function columnWidthEffects(view, start, index, remove, changes) {
  const pos = view.state.doc.lineAt(start).to
  const widths = view.state.field(tableWidths)
  const sizes = widths.get(pos)
  if (!sizes) return []
  const next = sizes.slice()
  if (remove) next.splice(index, 1)
  else next.splice(index, 0, Math.round(total(sizes) / sizes.length))
  return setWidths.of(remap(new Map(widths).set(pos, next), view.state.changes(changes)))
}

function commit(view, wrap, sizes) {
  const pos = view.state.doc.lineAt(view.posAtDOM(wrap)).to
  const widths = new Map(view.state.field(tableWidths))
  if (sizes) widths.set(pos, sizes)
  else if (!widths.delete(pos)) return
  view.dispatch({ effects: setWidths.of(widths), annotations: isolateHistory.of('full') })
}

export function applyWidths(wrap, sizes) {
  const table = wrap.firstChild
  const group = table.querySelector('colgroup')
  if (sizes?.length !== group.children.length) sizes = null
  table.style.tableLayout = sizes ? 'fixed' : ''
  table.style.width = sizes ? total(sizes) + 'px' : ''
  wrap.style.width = sizes ? 'min(100%, ' + (total(sizes) + 2) + 'px)' : ''
  for (let i = 0; i < group.children.length; i++) group.children[i].style.width = sizes ? sizes[i] + 'px' : ''
}

const minimum = 64
function resized(sizes, index, delta, available) {
  const next = sizes.slice()
  next[index] = Math.max(minimum, sizes[index] + Math.round(delta))
  // Move the boundary shared by two columns. Let a wide table scroll once its
  // neighbour reaches the minimum. The outside edge sizes the last column alone.
  if (index + 1 < sizes.length) {
    const overflow = Math.max(0, total(sizes) - available)
    const shift = next[index] - sizes[index]
    const compensation = shift > 0 ? -shift : Math.max(0, -shift - overflow)
    next[index + 1] = Math.max(minimum, sizes[index + 1] + compensation)
  }
  return next
}

const cleanup = new WeakMap()
export function removeHandles(wrap) {
  cleanup.get(wrap)?.()
  cleanup.delete(wrap)
}

export function addHandles(view, wrap) {
  const table = wrap.firstChild
  const headers = Array.from(table.tHead.rows[0].cells)
  const group = document.createElement('colgroup')
  table.prepend(group)
  const handles = headers.map((_, i) => {
    group.append(document.createElement('col'))
    const handle = document.createElement('span')
    handle.className = 'column-resizer'
    handle.tabIndex = 0
    handle.setAttribute('role', 'separator')
    handle.setAttribute('aria-orientation', 'vertical')
    handle.setAttribute('aria-label', '调整第 ' + (i + 1) + ' 列宽度')
    handle.setAttribute('aria-valuemin', minimum)
    handle.title = '拖动调整列宽，双击恢复自动列宽'
    wrap.append(handle)
    return handle
  })
  function measure() {
    // Round boundaries once so fractional column widths don't add an extra scrollbar.
    const edges = [...headers.map((header) => header.offsetLeft), table.offsetWidth]
    return headers.map((_, i) => edges[i + 1] - edges[i])
  }
  function position(sizes) {
    let edge = 0
    handles.forEach((handle, index) => {
      const size = sizes[index]
      edge += size
      handle.style.left = edge + 'px'
      handle.setAttribute('aria-valuenow', size)
      handle.setAttribute('aria-valuetext', size + ' px')
    })
  }
  const observer = new ResizeObserver(() => position(measure()))
  headers.forEach((header) => observer.observe(header))
  let cancelDrag
  cleanup.set(wrap, () => {
    observer.disconnect()
    cancelDrag?.()
  })

  handles.forEach((handle, index) => {
    handle.ondblclick = (event) => {
      event.preventDefault()
      commit(view, wrap, null)
    }
    handle.onkeydown = (event) => {
      const key = event.key.toLowerCase()
      if ((event.metaKey || event.ctrlKey) && (key === 'z' || key === 'y')) {
        const command = event.shiftKey || key === 'y' ? redo : undo
        command(view)
        if (!handle.isConnected) view.focus()
      } else if (key === 'enter') commit(view, wrap, null)
      else if (key === 'arrowleft' || key === 'arrowright') {
        const delta = (key === 'arrowleft' ? -1 : 1) * (event.shiftKey ? 24 : 8)
        commit(view, wrap, resized(measure(), index, delta, wrap.clientWidth))
      } else return
      event.preventDefault()
    }
    handle.onpointerdown = (event) => {
      if (event.button !== 0 || !event.isPrimary || cancelDrag) return
      event.preventDefault()
      handle.focus({ preventScroll: true })
      handle.setPointerCapture(event.pointerId)
      const sizes = measure()
      const available = wrap.clientWidth
      const scale = table.getBoundingClientRect().width / table.offsetWidth
      const start = event.clientX
      const original = view.state.field(tableWidths).get(view.state.doc.lineAt(view.posAtDOM(wrap)).to)
      let next
      handle.classList.add('dragging')
      function move(e) {
        if (e.pointerId !== event.pointerId) return
        const delta = (e.clientX - start) / scale
        next = Math.abs(delta) >= 1 ? resized(sizes, index, delta, available) : null
        applyWidths(wrap, next || original)
        position(next || sizes)
      }
      function finish(cancel) {
        handle.classList.remove('dragging')
        handle.onpointermove = handle.onpointerup = handle.onlostpointercapture = null
        document.removeEventListener('keydown', escape, true)
        window.removeEventListener('blur', cancelDrag)
        cancelDrag = null
        if (handle.hasPointerCapture(event.pointerId)) handle.releasePointerCapture(event.pointerId)
        if (!wrap.isConnected) return
        if (cancel) applyWidths(wrap, original)
        else if (next) commit(view, wrap, next)
      }
      function escape(e) {
        if (e.key !== 'Escape') return
        e.preventDefault()
        e.stopPropagation()
        finish(true)
      }
      cancelDrag = () => finish(true)
      document.addEventListener('keydown', escape, true)
      window.addEventListener('blur', cancelDrag)
      handle.onpointermove = move
      handle.onpointerup = (e) => {
        move(e)
        finish(false)
      }
      handle.onlostpointercapture = cancelDrag
    }
  })
}
