import { useId, useState, useLayoutEffect, useRef, useMemo } from 'react'
import { Check, ChevronDown, ChevronRight, Search, X } from 'lucide-react'
import { leafOf, parentOf } from './projects'
import { ProjectIcon, FolderIcon } from './project-icons'

const focusable = 'button:enabled, input:enabled'
export function Dialog({ title, icon: Icon, close, kind, children }) {
  const box = useRef(null)
  useLayoutEffect(() => {
    const previous = document.activeElement
    const root = box.current
    const initial = root.querySelector('[data-autofocus]') || root.querySelector(focusable)
    initial?.focus()
    if (kind === 'rename') initial?.select()
    return () => previous.focus({ preventScroll: true })
  }, [kind])
  function containFocus(e) {
    if (e.key !== 'Tab') return
    const items = [...box.current.querySelectorAll(focusable)].filter((el) => el.tabIndex >= 0)
    const end = e.shiftKey ? 0 : items.length - 1
    if (items[end] === e.target) {
      e.preventDefault()
      items[e.shiftKey ? items.length - 1 : 0].focus()
    }
  }
  return (
    <div
      className="backdrop"
      onPointerDown={(e) => {
        if (
          e.target === e.currentTarget &&
          !box.current.querySelector('.directory-button[aria-expanded="true"]')
        )
          close()
      }}
    >
      <section
        ref={box}
        className={'dialog dialog-' + kind}
        aria-label={title}
        aria-modal="true"
        role="dialog"
        onKeyDown={containFocus}
      >
        <div className="dialog-title">
          <span className="dialog-symbol">
            <Icon size={19} />
          </span>
          <b>{title}</b>
          <div className="fill" />
          <button className="ico" title="关闭" aria-label="关闭" onClick={close}>
            <X />
          </button>
        </div>
        {children}
      </section>
    </div>
  )
}

// Small button menus share keyboard navigation and return focus to their trigger.
export function Menu({ className, label, close, children, anchor }) {
  const popup = useRef(null)
  useLayoutEffect(() => {
    const box = popup.current
    function position() {
      const root = box.closest('.workspace')
      const frame = root.getBoundingClientRect()
      const scale = frame.width / root.offsetWidth
      let x = (anchor.x - frame.left) / scale
      let y = (anchor.y - frame.top) / scale
      if (anchor.trigger) {
        const bounds = anchor.trigger.getBoundingClientRect()
        const below = (bounds.bottom - frame.top) / scale + 6
        const above = (bounds.top - frame.top) / scale - box.offsetHeight - 6
        x = (bounds.left - frame.left) / scale
        y = below + box.offsetHeight > root.offsetHeight - 8 && above >= 8 ? above : below
      } else if (anchor.cell) {
        const bounds = anchor.cell.getBoundingClientRect()
        const right = (bounds.right - frame.left) / scale + 5
        const left = (bounds.left - frame.left) / scale - box.offsetWidth - 5
        const above = (bounds.top - frame.top) / scale - box.offsetHeight - 5
        if (right + box.offsetWidth + 8 <= root.offsetWidth) x = right
        else if (left >= 8) x = left
        else if (above >= 8) y = above
        else y = (bounds.bottom - frame.top) / scale + 5
      }
      box.style.left = Math.max(8, Math.min(x, root.offsetWidth - box.offsetWidth - 8)) + 'px'
      box.style.top = Math.max(8, Math.min(y, root.offsetHeight - box.offsetHeight - 8)) + 'px'
    }
    if (anchor) position()
    const previous = document.activeElement
    const selected = box.querySelector('[aria-checked="true"]')
    const current =
      box.querySelector('[data-autofocus]') || selected || box.querySelector('button:enabled') || box
    current.focus({ preventScroll: true })
    if (selected) selected.scrollIntoView({ block: 'nearest' })
    function outside(e) {
      if (
        anchor?.trigger?.contains(e.target) ||
        (anchor && e.target.closest('.row-more[aria-expanded="true"]'))
      )
        return
      if (!box.contains(e.target)) close()
    }
    document.addEventListener('pointerdown', outside)
    if (anchor?.cell || anchor?.trigger) document.addEventListener('focusin', outside)
    if (anchor) window.addEventListener('resize', position)
    return () => {
      if (anchor) window.removeEventListener('resize', position)
      document.removeEventListener('pointerdown', outside)
      if (anchor?.cell || anchor?.trigger) document.removeEventListener('focusin', outside)
      if (box.contains(document.activeElement)) previous.focus({ preventScroll: true })
    }
  }, [])
  function onKeyDown(e) {
    if (e.nativeEvent.isComposing) return
    if (e.key === 'Escape' || e.key === 'Tab') {
      e.preventDefault()
      close()
      return
    }
    const items = [...popup.current.querySelectorAll('button:enabled')]
    if (!items.length) return
    if (e.target.tagName === 'INPUT') {
      if (e.key === 'Enter') {
        e.preventDefault()
        items[0].click()
        return
      }
      if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return
      e.preventDefault()
      items[e.key === 'ArrowDown' ? 0 : items.length - 1].focus()
      return
    }
    const shortcut = items.find((item) => item.getAttribute('aria-keyshortcuts') === e.key)
    if (shortcut) {
      e.preventDefault()
      shortcut.click()
      return
    }
    const index = items.indexOf(e.target)
    const next = { ArrowDown: index + 1, ArrowUp: index - 1, Home: 0, End: items.length - 1 }[e.key]
    if (next === undefined) return
    e.preventDefault()
    items[(next + items.length) % items.length].focus()
  }
  return (
    <div
      className={'popover menu ' + className}
      role="menu"
      aria-label={label}
      ref={popup}
      tabIndex={-1}
      onKeyDown={onKeyDown}
    >
      {children}
    </div>
  )
}

export function directoryOrder(folders) {
  const children = new Map()
  for (const path of folders) {
    const parent = parentOf(path)
    if (!children.has(parent)) children.set(parent, [])
    children.get(parent).push(path)
  }
  const paths = []
  function visit(path, index, siblings) {
    paths.push({ path, last: !!siblings && index === siblings.length - 1 })
    children.get(path)?.forEach(visit)
  }
  visit('')
  return paths
}

export function DirectoryField({ project, value, onChange }) {
  const id = useId()
  const field = useRef(null)
  const trigger = useRef(null)
  const list = useRef(null)
  const [open, setOpen] = useState(false)
  const [index, setIndex] = useState(0)
  const [filter, setFilter] = useState('')
  const paths = useMemo(() => directoryOrder(project.folders), [project.folders])
  const query = filter.trim().toLowerCase()
  const options = query
    ? paths.filter(({ path }) => (path || project.name + ' 根目录').toLowerCase().includes(query))
    : paths
  const canFilter = paths.length > 7
  const parts = value ? value.split('/') : []
  function show() {
    trigger.current.focus({ preventScroll: true })
    setFilter('')
    setIndex(
      Math.max(
        paths.findIndex((entry) => entry.path === value),
        0,
      ),
    )
    setOpen(true)
  }
  function close() {
    setOpen(false)
    trigger.current.focus({ preventScroll: true })
  }
  function choose(path) {
    onChange(path)
    close()
  }
  useLayoutEffect(() => {
    if (!open) return
    const root = field.current.closest('.workspace')
    const fit = () => {
      const bounds = root.getBoundingClientRect()
      const rect = trigger.current.getBoundingClientRect()
      const scale = bounds.height / root.offsetHeight
      const below = (bounds.bottom - rect.bottom) / scale - 18
      const above = (rect.top - bounds.top) / scale - 18
      const flip = below < Math.min(265, paths.length * 36 + 22) && above > below
      field.current.style.setProperty('--space', Math.floor(flip ? above : below) + 'px')
      field.current.classList.toggle('flip', flip)
    }
    fit()
    const observer = new ResizeObserver(fit)
    observer.observe(root)
    function outside(e) {
      if (field.current.contains(e.target)) return
      if (e.target.closest('.backdrop') === e.target) {
        e.preventDefault()
        close()
      } else setOpen(false)
    }
    document.addEventListener('pointerdown', outside)
    field.current.querySelector('input')?.focus({ preventScroll: true })
    return () => {
      observer.disconnect()
      document.removeEventListener('pointerdown', outside)
    }
  }, [open, paths])
  useLayoutEffect(() => {
    if (open) list.current.children[index]?.scrollIntoView({ block: 'nearest' })
  }, [index, filter, open])
  function navigate(e) {
    if (e.nativeEvent.isComposing) return
    if (!open) {
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
        e.preventDefault()
        show()
      }
      return
    }
    if (e.key === 'Tab') {
      close()
      return
    }
    if (e.key === 'Escape') close()
    else if (e.key === 'Enter' || (e.key === ' ' && !canFilter)) {
      if (options[index]) choose(options[index].path)
    } else if (e.key === 'ArrowDown') setIndex((index + 1) % (options.length || 1))
    else if (e.key === 'ArrowUp') setIndex((index + options.length - 1) % (options.length || 1))
    else if (e.key === 'Home' && !canFilter) setIndex(0)
    else if (e.key === 'End' && !canFilter) setIndex(Math.max(0, options.length - 1))
    else return
    e.preventDefault()
  }
  const active = open && options.length ? id + '-' + index : undefined
  return (
    <div className="directory" ref={field} onKeyDown={navigate}>
      <label htmlFor={id + '-trigger'}>所在目录</label>
      <button
        type="button"
        className="field directory-button"
        role="combobox"
        ref={trigger}
        id={id + '-trigger'}
        aria-label="所在目录"
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={open ? id : undefined}
        aria-activedescendant={!canFilter ? active : undefined}
        title={[project.name, value].filter(Boolean).join('/')}
        onClick={open ? close : show}
      >
        <ProjectIcon icon={project.icon} />
        <span className="path-project">{project.name}</span>
        {parts.length > 1 && (
          <>
            <ChevronRight size={13} />
            <span className="path-parent">{parts.length > 2 ? '…' : parts[0]}</span>
          </>
        )}
        <ChevronRight size={13} />
        <span className="path-end">{leafOf(value) || '根目录'}</span>
        <ChevronDown className="caret" size={16} />
      </button>
      {open && (
        <div className="popover directories">
          {canFilter && (
            <div className="directory-search">
              <Search size={15} />
              <input
                placeholder="搜索目录"
                aria-label="搜索目录"
                role="combobox"
                aria-expanded="true"
                aria-controls={id}
                aria-activedescendant={active}
                value={filter}
                onChange={(e) => {
                  setFilter(e.target.value)
                  setIndex(0)
                }}
              />
            </div>
          )}
          <div role="listbox" aria-label="项目目录" id={id} ref={list}>
            {options.map(({ path, last }, i) => {
              const selected = path === value
              return (
                <button
                  type="button"
                  role="option"
                  id={id + '-' + i}
                  key={path}
                  tabIndex={-1}
                  aria-label={path || '根目录'}
                  aria-selected={selected}
                  data-active={index === i}
                  className={path && !query ? (last ? 'branch last' : 'branch') : undefined}
                  style={{ '--depth': path && !query ? Math.min(6, path.split('/').length) : 0 }}
                  title={path || project.name}
                  onMouseDown={(e) => e.preventDefault()}
                  onPointerMove={() => setIndex(i)}
                  onClick={() => choose(path)}
                >
                  <FolderIcon project={project} path={path} open={selected} />
                  <span>{path ? (query ? path : leafOf(path)) : project.name}</span>
                  {!path && <small>根目录</small>}
                  {selected && <Check size={16} className="tick" />}
                </button>
              )
            })}
            {!options.length && <div className="no-results">没有匹配的目录</div>}
          </div>
        </div>
      )}
    </div>
  )
}
