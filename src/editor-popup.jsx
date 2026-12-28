import { useLayoutEffect, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import { Check, ChevronLeft, ChevronRight } from 'lucide-react'

// Both editor menus live outside CodeMirror, so the document and its
// selection remain untouched while a submenu is open.
export function EditorPopup({
  anchor,
  view,
  title,
  heading,
  icon: Icon,
  items,
  close,
  className = '',
  preview,
}) {
  const root = view.dom.closest('.workspace')
  const menu = useRef(null)
  const flyout = useRef(null)
  const trigger = useRef(null)
  const timer = useRef()
  const [open, setOpen] = useState(null)
  const current = items.find((item) => item?.label === open)
  const compact = root.clientWidth < 462

  function hide() {
    clearTimeout(timer.current)
    setOpen(null)
    trigger.current?.focus({ preventScroll: true })
  }
  function show(button, item, focus) {
    clearTimeout(timer.current)
    trigger.current = button
    setOpen(item.label)
    if (focus)
      requestAnimationFrame(() =>
        flyout.current?.querySelector('[role=menuitem]:enabled')?.focus({ preventScroll: true }),
      )
  }
  useLayoutEffect(() => {
    const frame = root.getBoundingClientRect()
    const scale = root.clientWidth / frame.width
    const el = menu.current
    const left = (anchor.x - frame.left) * scale
    const top = (anchor.y - frame.top) * scale
    el.style.left = Math.max(6, Math.min(left, root.clientWidth - el.offsetWidth - 6)) + 'px'
    el.style.top = Math.max(6, Math.min(top, root.clientHeight - el.offsetHeight - 6)) + 'px'
    const previous = document.activeElement
    const first = anchor.keyboard ? el.querySelector('button:enabled') : el
    first?.focus({ preventScroll: true })
    const outside = (e) => {
      if (!el.contains(e.target) && !flyout.current?.contains(e.target)) close()
    }
    const scroll = view.scrollDOM
    const y = scroll.scrollTop
    const x = scroll.scrollLeft
    const table = anchor.cell?.closest('.md-table-scroll')
    const tableX = table?.scrollLeft
    function moved() {
      if (scroll.scrollTop !== y || scroll.scrollLeft !== x || table?.scrollLeft !== tableX) close()
    }
    scroll.addEventListener('scroll', moved, true)
    document.addEventListener('pointerdown', outside, true)
    document.addEventListener('focusin', outside)
    window.addEventListener('resize', close)
    window.addEventListener('blur', close)
    return () => {
      clearTimeout(timer.current)
      scroll.removeEventListener('scroll', moved, true)
      document.removeEventListener('pointerdown', outside, true)
      document.removeEventListener('focusin', outside)
      window.removeEventListener('resize', close)
      window.removeEventListener('blur', close)
      if (el.contains(document.activeElement) || flyout.current?.contains(document.activeElement)) {
        previous?.focus({ preventScroll: true })
      }
    }
  }, [anchor, view])
  useLayoutEffect(() => {
    const panel = flyout.current
    if (!panel || !trigger.current) return
    const el = menu.current
    const x = el.offsetLeft + el.offsetWidth - 2
    const y = el.offsetTop + trigger.current.offsetTop - el.scrollTop - 6
    panel.style.left =
      (compact
        ? el.offsetLeft
        : x + panel.offsetWidth + 6 <= root.clientWidth
          ? x
          : el.offsetLeft - panel.offsetWidth + 2) + 'px'
    panel.style.top =
      Math.max(6, Math.min(compact ? el.offsetTop : y, root.clientHeight - panel.offsetHeight - 6)) + 'px'
    if (!compact && panel.offsetLeft < 6)
      panel.style.left = Math.max(6, root.clientWidth - panel.offsetWidth - 6) + 'px'
  }, [open])

  function keydown(e) {
    if (e.isComposing) return
    const sub = flyout.current?.contains(e.target)
    const box = sub ? flyout.current : menu.current
    const buttons = [...box.querySelectorAll('button:enabled')]
    const index = buttons.indexOf(e.target)
    const next = {
      Home: 0,
      End: buttons.length - 1,
      ArrowDown: index + 1,
      ArrowUp: index < 0 ? -1 : index - 1,
    }[e.key]
    if (e.key === 'Escape' || e.key === 'Tab' || (e.key === 'ArrowLeft' && open)) {
      if (open && e.key !== 'Tab') hide()
      else close()
    } else if (e.key === 'ArrowRight' && !sub) {
      const item = items.find((entry) => entry?.label === e.target.dataset.label)
      if (item?.items) show(e.target, item, true)
    } else if (next !== undefined && buttons.length) {
      if (!sub) setOpen(null)
      const button = buttons[(next + buttons.length) % buttons.length]
      button.focus({ preventScroll: true })
      button.scrollIntoView({ block: 'nearest' })
    } else if (e.metaKey || e.ctrlKey) {
      close()
      return
    } else return
    e.preventDefault()
    e.stopPropagation()
  }
  function rows(entries, sub = false) {
    return entries.map((item, i) => {
      if (!item) return <div key={i} className="menu-rule" />
      const { icon: Glyph, label, items: nested, run, shortcut, disabled, selected } = item
      return (
        <button
          key={label}
          type="button"
          role="menuitem"
          data-label={label}
          className={item.tone}
          aria-label={label}
          disabled={!!disabled}
          title={typeof disabled === 'string' ? disabled : undefined}
          aria-haspopup={nested ? 'menu' : undefined}
          aria-expanded={nested ? open === label : undefined}
          onPointerEnter={(e) => {
            if (e.pointerType === 'touch') return
            clearTimeout(timer.current)
            if (sub) return
            const button = e.currentTarget
            timer.current = setTimeout(
              () => (nested && !disabled ? show(button, item, false) : setOpen(null)),
              125,
            )
            preview?.(disabled ? '' : item.id || '')
          }}
          onPointerLeave={() => preview?.('')}
          onFocus={(e) => {
            if (e.target.matches(':focus-visible')) preview?.(item.id || '')
          }}
          onClick={(e) => {
            if (nested) return show(e.currentTarget, item, true)
            close()
            run()
          }}
        >
          <Glyph />
          <span>{label}</span>
          {nested ? (
            <ChevronRight className="trailing" />
          ) : selected ? (
            <Check className="trailing" />
          ) : shortcut ? (
            <kbd>{shortcut}</kbd>
          ) : null}
        </button>
      )
    })
  }
  return createPortal(
    <>
      <div
        ref={menu}
        tabIndex={-1}
        className={'popover menu context-menu editor-popup ' + className}
        role="menu"
        aria-label={title}
        onKeyDown={keydown}
        onScroll={() => {
          if (open) setOpen(null)
        }}
        onContextMenu={(e) => e.preventDefault()}
      >
        <div className="context-menu-heading">
          <Icon size={15} />
          <span>{heading || title}</span>
        </div>
        {rows(items)}
      </div>
      {current?.items && (
        <div
          key={open}
          ref={flyout}
          className="popover menu context-menu editor-popup editor-submenu"
          role="menu"
          aria-label={open}
          onKeyDown={keydown}
          onPointerEnter={() => clearTimeout(timer.current)}
          onContextMenu={(e) => e.preventDefault()}
        >
          {compact && (
            <button type="button" onClick={hide}>
              <ChevronLeft />
              {open}
            </button>
          )}
          {rows(current.items, true)}
        </div>
      )}
    </>,
    root,
  )
}
