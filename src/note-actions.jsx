import { dirty } from './desktop'
import { FileIcon } from './file-icon'
import { useLayoutEffect, useMemo, useRef, useState } from 'react'
import { Check, Search } from 'lucide-react'
import { directoryOrder } from './controls'
import { FolderIcon } from './project-icons'
import { leafOf } from './projects'

function NoteLocation({ owner, note }) {
  return (
    <div className="note-location" title={owner.name + '/' + note.path}>
      <FileIcon filename={note.filename} size={20} />
      <div>
        <strong>{note.filename}</strong>
        <span>{[owner.name, note.folder].filter(Boolean).join(' / ')}</span>
      </div>
    </div>
  )
}

export function DeleteNote({ owner, note, remove, close, error }) {
  return (
    <>
      <NoteLocation owner={owner} note={note} />
      <p>
        {owner.nativeId
          ? '文件将移到项目内的 .paper-isle-trash 回收目录。'
          : '将从当前项目移除这个文件。磁盘上的原文件会保留。'}
        {dirty(note) && '尚未保存的更改不会写入回收目录。'}
      </p>
      {error && <small role="alert">{error}</small>}
      <div className="dialog-actions">
        <button data-autofocus onClick={close}>
          取消
        </button>
        <button className="destructive" onClick={remove}>
          删除
        </button>
      </div>
    </>
  )
}

export function MoveNote({ projects, owner, note, move, close }) {
  const [filter, setFilter] = useState('')
  const [selection, setSelection] = useState(null)
  const [error, setError] = useState('')
  const list = useRef(null)
  const directories = useMemo(
    () =>
      [owner, ...projects.filter((p) => p !== owner)].flatMap((project) =>
        directoryOrder(project.folders).map(({ path, last }) => ({
          project,
          path,
          last,
          name: project.name + '/' + (path || '根目录'),
          current: project.id === owner.id && path === note.folder,
        })),
      ),
    [projects, owner, note.folder],
  )
  const query = filter.trim().toLowerCase()
  const results = query ? directories.filter((row) => row.name.toLowerCase().includes(query)) : directories
  const chosen = results.includes(selection) ? selection : null
  const index = results.indexOf(chosen)
  useLayoutEffect(() => {
    if (index !== -1) list.current.children[index]?.scrollIntoView({ block: 'nearest' })
    else list.current.scrollTop = 0
  }, [index, filter])
  function select(row) {
    setError('')
    setSelection(row)
  }
  function navigate(e) {
    if (e.nativeEvent.isComposing || !['ArrowDown', 'ArrowUp'].includes(e.key)) return
    e.preventDefault()
    const valid = results.filter((row) => !row.current)
    if (!valid.length) return
    const next =
      e.key === 'ArrowDown'
        ? valid.indexOf(chosen) + 1
        : valid.indexOf(chosen) <= 0
          ? valid.length - 1
          : valid.indexOf(chosen) - 1
    select(valid[next % valid.length])
  }
  return (
    <form
      onSubmit={async (e) => {
        e.preventDefault()
        if (chosen) setError((await move(chosen.project, chosen.path)) || '')
      }}
    >
      <NoteLocation owner={owner} note={note} />
      <div className="move-tree">
        <div className="directory-search">
          <Search size={15} />
          <input
            data-autofocus
            role="combobox"
            aria-label="搜索目标目录"
            aria-expanded="true"
            aria-controls="destinations"
            aria-activedescendant={chosen ? 'move-' + index : undefined}
            placeholder="搜索项目或文件夹"
            value={filter}
            onKeyDown={navigate}
            onChange={(e) => {
              setFilter(e.target.value)
              select(null)
            }}
          />
        </div>
        <div className="directories" id="destinations" role="listbox" aria-label="移动到" ref={list}>
          {results.map((row, i) => {
            const { project, path, last, current, name } = row
            return (
              <button
                key={name}
                id={'move-' + i}
                type="button"
                role="option"
                aria-label={name}
                aria-selected={row === chosen}
                disabled={current}
                title={name}
                tabIndex={-1}
                className={path && !query ? (last ? 'branch last' : 'branch') : undefined}
                style={{ '--depth': path && !query ? Math.min(6, path.split('/').length) : 0 }}
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => select(row)}
              >
                <FolderIcon project={project} path={path} open={row === chosen} />
                <span>{path ? (query ? name : leafOf(path)) : project.name}</span>
                {!path && <small>根目录</small>}
                {current && <small className="here">当前位置</small>}
                {row === chosen && <Check className="tick" size={16} />}
              </button>
            )
          })}
          {!results.length && <div className="no-results">没有匹配的目录</div>}
        </div>
      </div>
      {error && (
        <small id="entry-error" role="alert">
          {error}
        </small>
      )}
      <div className="dialog-actions">
        <button type="button" onClick={close}>
          取消
        </button>
        <button type="submit" disabled={!chosen || !!error}>
          移动
        </button>
      </div>
    </form>
  )
}
