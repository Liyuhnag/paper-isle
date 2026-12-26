import { useLayoutEffect, useState } from 'react'
import { createPortal } from 'react-dom'
import { Table2 } from 'lucide-react'
import { Menu } from './controls'
import { changeTable } from './table'

const actions = [
  ['above', '在上方插入行'],
  ['below', '在下方插入行'],
  ['left', '在左侧插入列'],
  ['right', '在右侧插入列'],
  ['deleteRow', '删除行'],
  ['deleteColumn', '删除列'],
]

function ActionIcon({ action }) {
  const angle = { above: 0, below: 180, left: -90, right: 90 }[action]
  return (
    <svg
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.7"
      strokeLinecap="round"
      aria-hidden="true"
    >
      {angle !== undefined ? (
        <g transform={'rotate(' + angle + ' 12 12)'}>
          <rect x="2.5" y="11.5" width="19" height="9" rx="2" />
          <path d="M12 12v8M9 5.5h6M12 2.5v6" />
        </g>
      ) : (
        <>
          <rect
            x="2.5"
            y="6"
            width="19"
            height="12"
            rx="2"
            transform={action === 'deleteColumn' ? 'rotate(90 12 12)' : undefined}
          />
          <path d="M9 12h6" />
        </>
      )}
    </svg>
  )
}

export function TableMenu({ view, anchor, close }) {
  const [preview, setPreview] = useState('')
  const { cell } = anchor
  const row = cell.parentNode
  const table = row.closest('table')
  const header = row.rowIndex === 0
  const disabled = {
    above: header && '表头必须位于首行',
    deleteRow: header && '需保留表头',
    deleteColumn: row.cells.length === 1 && '需至少保留一列',
  }
  useLayoutEffect(() => {
    cell.classList.add('menu-target')
    // A scroll bringing the cell into view can be delivered after the context menu opens.
    const wrap = table.parentNode
    const left = wrap.scrollLeft
    const top = view.scrollDOM.scrollTop
    const dismissIfMoved = () => {
      if (wrap.scrollLeft !== left || view.scrollDOM.scrollTop !== top) close()
    }
    view.scrollDOM.addEventListener('scroll', dismissIfMoved, true)
    return () => {
      cell.classList.remove('menu-target')
      view.scrollDOM.removeEventListener('scroll', dismissIfMoved, true)
    }
  }, [cell, view])
  useLayoutEffect(() => {
    if (!preview) return
    const cells = ['above', 'below', 'deleteRow'].includes(preview)
      ? Array.from(row.cells)
      : Array.from(table.rows, (tr) => tr.cells[cell.cellIndex])
    for (const item of cells) item.dataset.preview = preview
    return () => {
      for (const item of cells) delete item.dataset.preview
    }
  }, [preview, cell])
  return createPortal(
    <Menu className="context-menu table-menu" label="表格操作" anchor={anchor} close={close}>
      <div className="context-menu-heading">
        <Table2 size={16} />
        <span>
          {header ? '表头' : '第 ' + (row.rowIndex + 1) + ' 行'} · 第 {cell.cellIndex + 1} 列
        </span>
      </div>
      {actions.map(([action, label], i) => (
        <div key={action}>
          {i > 0 && i % 2 === 0 && <div className="menu-rule" />}
          <button
            role="menuitem"
            className={action.startsWith('delete') ? 'danger' : ''}
            disabled={!!disabled[action]}
            title={disabled[action] || undefined}
            onPointerEnter={() => setPreview(disabled[action] ? '' : action)}
            onPointerLeave={() => setPreview('')}
            onFocus={(e) => {
              if (e.currentTarget.matches(':focus-visible')) setPreview(action)
            }}
            onClick={() => {
              close()
              changeTable(view, cell, action)
            }}
          >
            <ActionIcon action={action} />
            {label}
          </button>
        </div>
      ))}
    </Menu>,
    cell.closest('.workspace'),
  )
}
