import { useLayoutEffect, useState } from 'react'
import { AlignLeft, AlignCenter, AlignRight, ArrowDownAZ, ArrowUpZA, Table2, Download } from 'lucide-react'
import { EditorPopup } from './editor-popup'
import { desktop } from './desktop'
import { stem } from './formats'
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

async function exportTable(table, filename, notify) {
  function field(cell) {
    let text = cell.textContent
    // Treat formulas as text when the CSV is opened in a spreadsheet.
    if (/^\s*[=+@-]/.test(text) && !/^[+-]?(?:\d+\.?\d*|\.\d+)$/.test(text.trim())) text = "'" + text
    return '"' + text.replaceAll('"', '""') + '"'
  }
  const content = Array.from(table.rows, (row) => Array.from(row.cells, field).join(',')).join('\r\n')
  const csv = new Blob(['\ufeff', content, '\r\n'], { type: 'text/csv;charset=utf-8' })
  const name = stem(filename) + '.csv'
  if (desktop) {
    try {
      if (await desktop.exportFile(name, csv)) notify('表格已导出')
    } catch (e) {
      notify(String(e))
    }
  } else {
    const link = document.createElement('a')
    link.href = URL.createObjectURL(csv)
    link.download = name
    link.click()
    setTimeout(() => URL.revokeObjectURL(link.href), 5000)
  }
}

export function TableMenu({ view, anchor, close, notify, doc }) {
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
    return () => cell.classList.remove('menu-target')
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
  const change = (id, label, icon, selected) => ({
    id,
    label,
    icon,
    selected,
    disabled: disabled[id],
    tone: id.startsWith('delete') ? 'danger' : '',
    run: () => changeTable(view, cell, id),
  })
  const entries = actions.map(([id, label]) => change(id, label, () => <ActionIcon action={id} />))
  const items = [
    ...entries.slice(0, 2),
    null,
    ...entries.slice(2, 4),
    null,
    {
      label: '列对齐',
      icon: AlignLeft,
      items: [
        change('align-left', '左对齐', AlignLeft, cell.style.textAlign === 'left'),
        change('align-center', '居中对齐', AlignCenter, cell.style.textAlign === 'center'),
        change('align-right', '右对齐', AlignRight, cell.style.textAlign === 'right'),
      ],
    },
    {
      label: '按此列排序',
      icon: ArrowDownAZ,
      disabled: table.rows.length < 3,
      items: [change('ascending', '升序', ArrowDownAZ), change('descending', '降序', ArrowUpZA)],
    },
    { label: '导出 CSV', icon: Download, run: () => exportTable(table, doc.filename, notify) },
    null,
    ...entries.slice(4),
  ]
  return (
    <EditorPopup
      anchor={anchor}
      view={view}
      className="table-menu"
      title="表格操作"
      heading={
        (header ? '表头' : '第 ' + (row.rowIndex + 1) + ' 行') + ' · 第 ' + (cell.cellIndex + 1) + ' 列'
      }
      icon={Table2}
      close={close}
      items={items}
      preview={setPreview}
    />
  )
}
