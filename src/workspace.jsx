import { useLayoutEffect, useRef, useState } from 'react'

export const dockTree = 650
export const dockAgent = 760
export const dockBoth = 940

const storageKey = 'paper-isle.panes.v1'
const min = { library: 196, agent: 288 }
const minEditor = 400
const maxLibrary = 480
const clamp = (value, low, high) => Math.min(high, Math.max(low, Math.round(value)))

function readWidths() {
  try {
    const saved = JSON.parse(localStorage.getItem(storageKey))
    const result = {}
    for (const side of Object.keys(min)) {
      if (Number.isFinite(saved?.[side]) && saved[side] >= min[side]) result[side] = saved[side]
    }
    return result
  } catch {
    return {}
  }
}

// Keep preferences in pixels. Narrowing the window temporarily constrains
// the visible panels without replacing the user's preferred widths.
function fit(width, library, agent, outline, preferred) {
  const room = width - minEditor
  const defaultLibrary = outline ? clamp(width * 0.21, 220, 350) : clamp(width * 0.186, 211, 296)
  const defaultAgent = clamp(width * 0.28, min.agent, 440)
  const tree = library
    ? clamp(
        preferred.library ?? defaultLibrary,
        min.library,
        Math.min(maxLibrary, room - (agent ? min.agent : 0)),
      )
    : 0
  const chat = agent ? clamp(preferred.agent ?? defaultAgent, min.agent, room - tree) : 0
  return { library: tree, agent: chat }
}

// Only this wrapper rerenders while dragging. The editor, stream and tree
// remain mounted, including their selection, scroll position and undo state.
export function Workspace({ layout, left, right, dark, style, children }) {
  const root = useRef(null)
  const [width, setWidth] = useState(innerWidth)
  const [saved, setSaved] = useState(readWidths)
  const [preview, setPreview] = useState(null)
  const drag = useRef(null)
  const outline = layout === 'C'
  const library = left && width >= dockTree
  const agent = right && width >= dockAgent
  const sizes = fit(width, library, agent, outline, preview ?? saved)

  function cancel() {
    drag.current = null
    setPreview(null)
  }
  useLayoutEffect(() => {
    const observer = new ResizeObserver(() => setWidth(root.current.clientWidth))
    observer.observe(root.current)
    const escape = (event) => {
      if (drag.current && event.key === 'Escape') {
        event.preventDefault()
        cancel()
      }
    }
    window.addEventListener('keydown', escape, true)
    window.addEventListener('blur', cancel)
    return () => {
      observer.disconnect()
      window.removeEventListener('keydown', escape, true)
      window.removeEventListener('blur', cancel)
    }
  }, [])
  useLayoutEffect(cancel, [width, layout, left, right])

  useLayoutEffect(() => {
    try {
      localStorage.setItem(storageKey, JSON.stringify(saved))
    } catch {}
  }, [saved])

  function divider(side) {
    const opposite = side === 'library' ? 'agent' : 'library'
    const onRight = side === 'agent' || outline
    const direction = onRight ? -1 : 1
    const position =
      side === 'agent' ? width - sizes.agent : outline ? width - sizes.agent - sizes.library : sizes.library
    const label = side === 'agent' ? 'Agent 栏宽度' : '项目栏宽度'
    const limit = (initial) =>
      Math.min(side === 'library' ? maxLibrary : width, width - minEditor - initial[opposite])

    function resized(current, initial, value) {
      const next = { ...current, [side]: clamp(value, min[side], limit(initial)) }
      // A constrained neighbor must keep its edge when this divider moves.
      if (fit(width, library, agent, outline, next)[opposite] !== initial[opposite])
        next[opposite] = initial[opposite]
      return next
    }
    function move(e, finish) {
      const start = drag.current
      if (!start || start.id !== e.pointerId) return
      const delta = Math.round((e.clientX - start.x) * start.scale)
      if (!delta) {
        if (finish) cancel()
        else setPreview(saved)
        return
      }
      const next = resized(saved, start.sizes, start.sizes[side] + direction * delta)
      if (finish) {
        cancel()
        setSaved(next)
      } else setPreview(next)
    }
    function reset() {
      cancel()
      setSaved((current) => {
        const next = { ...current }
        delete next[side]
        return next
      })
    }
    return (
      <div
        className="pane-divider"
        data-dragging={drag.current?.side === side || undefined}
        role="separator"
        aria-label={label}
        aria-controls={side + '-pane'}
        aria-orientation="vertical"
        aria-valuemin={min[side]}
        aria-valuemax={limit(sizes)}
        aria-valuenow={sizes[side]}
        aria-valuetext={sizes[side] + ' 像素'}
        tabIndex={0}
        title={'拖动调整' + label + '，双击恢复默认'}
        style={{ left: position }}
        onDoubleClick={reset}
        onKeyDown={(e) => {
          const key = e.key
          if (!['Enter', 'ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(key)) return
          e.preventDefault()
          if (key === 'Enter') return reset()
          cancel()
          const delta = direction * (e.shiftKey ? 40 : 12) * (key === 'ArrowLeft' ? -1 : 1)
          // Resolve against the last committed widths, including rapid keys
          // sent to both dividers before the next paint.
          setSaved((current) => {
            const initial = fit(width, library, agent, outline, current)
            const value = key === 'Home' ? min[side] : key === 'End' ? limit(initial) : initial[side] + delta
            return resized(current, initial, value)
          })
        }}
        onPointerDown={(e) => {
          if (e.button !== 0 || !e.isPrimary || drag.current) return
          e.preventDefault()
          e.currentTarget.setPointerCapture(e.pointerId)
          drag.current = {
            id: e.pointerId,
            side,
            x: e.clientX,
            scale: width / root.current.getBoundingClientRect().width,
            sizes,
          }
          setPreview(saved)
        }}
        onPointerMove={(e) => move(e, false)}
        onPointerUp={(e) => move(e, true)}
        onLostPointerCapture={cancel}
        onPointerCancel={cancel}
      />
    )
  }
  return (
    <div
      ref={root}
      className={
        'workspace variant-' +
        layout +
        (dark ? ' dark' : '') +
        (left ? ' has-left' : '') +
        (right ? ' has-right' : '') +
        (preview ? ' resizing-panes' : '')
      }
      style={{
        ...style,
        '--side-w': library ? sizes.library + 'px' : undefined,
        '--agent-w': agent ? sizes.agent + 'px' : undefined,
      }}
    >
      {children}
      {library && divider('library')}
      {agent && divider('agent')}
    </div>
  )
}
