import { dirty } from './desktop'
import { FileIcon } from './file-icon'
import { useEffect, useRef, useState } from 'react'
import {
  ChevronDown,
  ChevronRight,
  Ellipsis,
  FilePlus2,
  FolderClosed,
  FolderPlus,
  FolderInput,
  Image,
  Trash2,
  PencilLine,
  Plus,
  RefreshCw,
  Shapes,
} from 'lucide-react'
import { leafOf, parentOf } from './projects'
import { FolderIcon, ProjectIcon } from './project-icons'
import { Menu } from './controls'
import { ProjectPicture } from './document-actions'

export function TreeMenu({ project, path, note, anchor, close, choose, refreshing }) {
  const label = leafOf(path) || project.name
  return (
    <Menu className="context-menu tree-menu" label={label + '的操作'} close={close} anchor={anchor}>
      <div className="context-menu-heading tree-menu-heading" title={path || label}>
        {note ? (
          <FileIcon filename={note.filename} />
        ) : (
          <FolderIcon project={project} path={path} open={project.expanded.includes(path)} />
        )}
        <span>{label}</span>
      </div>
      {!note && (
        <>
          <button role="menuitem" onClick={() => choose('new')}>
            <FilePlus2 />
            新建笔记
          </button>
          <button role="menuitem" onClick={() => choose('folder')}>
            <FolderPlus />
            新建文件夹
          </button>
          <div className="menu-rule" />
        </>
      )}
      <button role="menuitem" aria-keyshortcuts="F2" onClick={() => choose('rename')}>
        <PencilLine />
        重命名<kbd aria-hidden="true">F2</kbd>
      </button>
      {note ? (
        <>
          <button role="menuitem" onClick={() => choose('move')}>
            <FolderInput />
            移动到…
          </button>
          <div className="menu-rule" />
          <button role="menuitem" className="danger" onClick={() => choose('delete')}>
            <Trash2 />
            删除
          </button>
        </>
      ) : (
        <button role="menuitem" onClick={() => choose('icon')}>
          <Shapes />
          更换图标
        </button>
      )}
      {!path && (
        <>
          <div className="menu-rule" />
          {project.nativeId && (
            <button role="menuitem" disabled={refreshing} onClick={() => choose('refresh')}>
              <RefreshCw />
              重新读取项目
            </button>
          )}
          <button role="menuitem" onClick={() => choose('closeProject')}>
            <FolderClosed />
            关闭项目
          </button>
        </>
      )}
    </Menu>
  )
}

// The menu belongs to the row under the pointer, independent of the active document.
function TreeRow({ project, path = '', actions, children, className }) {
  const { target, open } = actions
  const label = leafOf(path) || project.name
  const marked = target?.id === project.id && target.path === path
  function show(event, atPointer = false) {
    event.preventDefault()
    const row = event.currentTarget.closest('.tree-row')
    const bounds = row.getBoundingClientRect()
    const anchor =
      atPointer && (event.clientX || event.clientY)
        ? { x: event.clientX + 2, y: event.clientY + 2 }
        : { x: bounds.right - 29, y: bounds.bottom - 2 }
    if (atPointer) row.querySelector('.folder, .project-switch, .file').focus({ preventScroll: true })
    open(project, path, 'treeMenu', anchor)
  }
  function keydown(e) {
    if (className === 'note-row' && (e.key === 'Delete' || (e.metaKey && e.key === 'Backspace'))) {
      e.preventDefault()
      open(project, path, 'delete')
    }
    if (e.key === 'ContextMenu' || (e.shiftKey && e.key === 'F10')) show(e)
    if (e.key === 'F2') {
      e.preventDefault()
      open(project, path, 'rename')
    }
  }
  return (
    <div
      className={'tree-row ' + className + (marked ? ' menu-open' : '')}
      onContextMenu={(e) => show(e, true)}
      onKeyDown={keydown}
    >
      {children}
      <button
        className="row-more"
        aria-label={label + '的操作'}
        title={label + '的操作'}
        aria-haspopup="menu"
        aria-expanded={marked}
        onClick={(e) => (marked ? actions.close() : show(e))}
      >
        <Ellipsis size={16} />
      </button>
    </div>
  )
}

function Branch({ project, active, visit, toggleFolder, actions }) {
  const { files, folders, expanded, name, current, id } = project
  const [picture, setPicture] = useState(null)
  const expandedSet = new Set(expanded)
  const children = new Map()
  const add = (path, item) => {
    if (!children.has(path)) children.set(path, [])
    children.get(path).push(item)
  }
  folders.forEach((path) => add(parentOf(path), { path }))
  for (const [path, image] of project.images) {
    if (!path.startsWith('https://') && (!parentOf(path) || folders.includes(parentOf(path))))
      add(parentOf(path), { path, image })
  }
  files.forEach((file) => add(file.conflict?.removed ? '' : file.folder, { path: file.path, file }))

  function list(folder, depth) {
    const entries = children.get(folder)
    if (!entries)
      return (
        <button
          className="file add-first"
          style={{ '--depth': depth }}
          onClick={() => actions.open(project, folder, 'new')}
        >
          <Plus />
          新建笔记
        </button>
      )
    return entries.map(({ path, file, image }) => {
      if (image) {
        const filename = leafOf(path)
        return (
          <button
            key={path}
            className="file project-image"
            title={name + '/' + path}
            style={{ '--depth': depth }}
            onClick={() => setPicture({ file: image, filename })}
          >
            <Image />
            <span>{filename}</span>
          </button>
        )
      }
      if (file) {
        const selected = active && current === file.id
        if (file.conflict?.removed)
          return (
            <button
              key={file.id}
              className={'file recovered-note' + (selected ? ' active' : '')}
              data-note-id={file.id}
              title={'磁盘文件已删除 · ' + path}
              aria-current={selected ? 'page' : undefined}
              style={{ '--depth': depth }}
              onClick={() => visit(id, file.id)}
            >
              <FileIcon filename={file.filename} />
              <span>{file.filename}</span>
              <small>待另存</small>
            </button>
          )
        return (
          <TreeRow key={file.id} className="note-row" project={project} path={path} actions={actions}>
            <button
              data-note-id={file.id}
              title={name + '/' + path}
              aria-current={selected ? 'page' : undefined}
              className={'file' + (selected ? ' active' : '')}
              style={{ '--depth': depth }}
              onClick={() => visit(id, file.id)}
            >
              <FileIcon filename={file.filename} />
              <span>{file.filename}</span>
              {dirty(file) && <i className="unsaved-dot" title="未保存" />}
            </button>
          </TreeRow>
        )
      }
      const open = expandedSet.has(path)
      return (
        <div className="tree-group" key={path} style={{ '--depth': depth }}>
          <TreeRow className="folder-row" project={project} path={path} actions={actions}>
            <button
              className="folder"
              title={path}
              onClick={() => toggleFolder(id, path)}
              aria-expanded={open}
            >
              {open ? <ChevronDown /> : <ChevronRight />}
              <FolderIcon project={project} path={path} open={open} />
              <span>{leafOf(path)}</span>
            </button>
          </TreeRow>
          {open && <div className="children">{list(path, depth + 1)}</div>}
        </div>
      )
    })
  }
  return (
    <>
      {list('', 0)}
      {picture && <ProjectPicture {...picture} close={() => setPicture(null)} />}
    </>
  )
}

export function ProjectTree({ workspace, visit, actions }) {
  const { projects, project: current, toggleProject, toggleFolder } = workspace
  const tree = useRef(null)
  const counts = useRef(new Map())
  useEffect(() => {
    for (const p of projects) {
      const old = counts.current.get(p.id)
      counts.current.set(p.id, p.folders.length)
      if (p.id === current.id && old !== undefined && old < p.folders.length) {
        const row = tree.current.querySelector('[data-project-id="' + p.id + '"]')
        const folders = [...row.querySelectorAll('.folder')]
        folders.find((el) => el.title === p.folders.at(-1))?.scrollIntoView({ block: 'nearest' })
      }
    }
  }, [projects])
  useEffect(() => {
    const el =
      tree.current.querySelector('.file.active') || tree.current.querySelector('.project-row.current')
    el?.scrollIntoView({ block: 'nearest' })
  }, [current?.id, current?.current])
  return (
    <div className="projects" ref={tree}>
      {projects.map((project) => {
        const { id, name, open, icon, files } = project
        const active = current.id === id
        return (
          <section key={id} data-project-id={id} className="project" aria-label={name}>
            <TreeRow
              className={'project-row ' + (active ? 'current' : '')}
              project={project}
              actions={actions}
            >
              <button
                className="project-switch"
                title={'项目 · ' + name}
                aria-expanded={open}
                onClick={() => toggleProject(id)}
              >
                <ProjectIcon icon={icon} />
                <span className="project-name">{name}</span>
                <small title={files.length + ' 个文件'}>{files.length}</small>
              </button>
              <button
                className="disclose"
                aria-label={(open ? '折叠' : '展开') + name}
                aria-expanded={open}
                onClick={() => toggleProject(id)}
              >
                {open ? <ChevronDown /> : <ChevronRight />}
              </button>
            </TreeRow>
            {open && (
              <Branch
                project={project}
                active={active}
                visit={visit}
                toggleFolder={toggleFolder}
                actions={actions}
              />
            )}
          </section>
        )
      })}
    </div>
  )
}
