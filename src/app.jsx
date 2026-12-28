// Interactive design study. ?variant=A/B/C opens the layout comparison controls.
import { useState, useRef, useEffect, useLayoutEffect, useMemo } from 'react'
import { createRoot } from 'react-dom/client'
import {
  ArrowLeft,
  ArrowRight,
  Check,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  Code2,
  Download,
  Ellipsis,
  FilePlus2,
  Folder,
  FolderPlus,
  FolderInput,
  Trash2,
  Undo2,
  PencilLine,
  Shapes,
  Maximize,
  Minimize,
  Moon,
  PanelLeft,
  PanelLeftClose,
  Search,
  Save,
  Settings2,
  Sparkles,
  Sun,
  X,
  FileCode2,
  Columns3,
  LoaderCircle,
  RefreshCw,
} from 'lucide-react'
import { desktop, dirty } from './desktop'
import { Logo } from './art'
import { Agent } from './agent'
import { useAgentPreferences } from './agent-options'
import { agentChat } from './agent-chat'
import { CommandMenu } from './commands'
import { useShortcuts } from './shortcuts'
import { applyUpload } from './upload-result'
import { PictureDialog } from './document-actions'
import { Journal, jump } from './editor'
import { leafOf, readDirectory, readDesktopProject, useProjects } from './projects'
import { downloadBlob, extension, fileType, formats, stem } from './formats'
import { FileIcon } from './file-icon'
import { outline } from './structured'
import { Dialog, DirectoryField, Menu } from './controls'
import { ProjectTree, TreeMenu } from './project-tree'
import { MoveNote, DeleteNote } from './note-actions'
import { IconPicker } from './project-icons'
import { SettingsPage, layouts } from './settings'
import { useTypography } from './themes'
import { Workspace, dockTree, dockBoth, dockAgent } from './workspace'

const variants = layouts.map((option) => option.code)
const initial = new URLSearchParams(location.search).get('variant')
const variant = variants.includes(initial) ? initial : 'A'
const start = { from: 0, to: 0, line: 1, col: 1 }
function Icon({ label, icon: Pic, action, active, disabled }) {
  return (
    <button
      className={'ico' + (active ? ' on' : '')}
      title={label}
      aria-label={label}
      onClick={action}
      disabled={disabled}
    >
      <Pic />
    </button>
  )
}
function App() {
  const workspace = useProjects()
  const agents = useAgentPreferences()
  const { project, doc, update, refreshProject } = workspace
  const { files = [], trail = [], pointer = 0 } = project || {}
  const editorKey = project?.nativeId ? project.nativeId + '/' + doc?.id : doc?.id
  const chat = useMemo(() => doc && agentChat(project, doc.id, refreshProject), [editorKey])
  const type = fileType(doc?.filename) || 'markdown'
  const isMarkdown = type === 'markdown'
  const picker = useRef(null)
  const [loading, setLoading] = useState(false)
  const [refreshing, setRefreshing] = useState(new Set())
  const [recent, setRecent] = useState([])
  const [writing, setWriting] = useState(0)
  const unsaved = writing > 0 || workspace.projects.some((p) => p.files.some(dirty))
  useEffect(() => {
    if (!project && desktop)
      desktop
        .recent()
        .then(setRecent)
        .catch(() => setRecent([]))
  }, [project?.id])
  useLayoutEffect(() => {
    desktop?.dirty(unsaved)
  }, [unsaved])
  useEffect(() => {
    if (desktop) document.title = (doc ? (dirty(doc) ? '• ' : '') + doc.filename + ' — ' : '') + '纸屿'
  }, [doc?.filename, dirty(doc)])
  const [layout, setLayout] = useState(variant)
  const [compare, setCompare] = useState(variants.includes(initial))
  const [left, setLeft] = useState(variant !== 'B' && innerWidth >= dockTree)
  const previousWidth = useRef(innerWidth)
  const [right, setRight] = useState(!desktop && variant === 'A' && innerWidth >= dockBoth)
  const [tree, setTree] = useState(variant !== 'C')
  const [source, setSource] = useState(false)
  const [selection, setSelection] = useState(start)
  const [settings, setSettings] = useState(null)
  const previousInput = useRef(null)
  const showAgent = right && !!doc && !settings
  const [menu, setMenu] = useState('')
  const [query, setQuery] = useState('')
  const typedType = fileType(query.trim())
  const [result, setResult] = useState(0)
  const [error, setError] = useState('')
  const [destination, setDestination] = useState('')
  const [target, setTarget] = useState(null)
  const owner = workspace.projects.find((p) => p.id === target?.id) || project
  const targetNote = target?.noteId ? owner?.files.find((f) => f.id === target.noteId) : null
  const typography = useTypography(project)
  const { dark, setDark } = typography
  const shortcuts = useShortcuts()
  const [scale, setScale] = useState(1)
  const [notice, setNotice] = useState('')
  const view = useRef(null)
  const imageRange = useRef(null)
  const pendingJump = useRef(null)
  useLayoutEffect(() => {
    setSelection(start)
    const pending = pendingJump.current
    if (pending?.id === doc?.id && pending && view.current) {
      jump(view.current, pending.offset)
      pendingJump.current = null
    }
  }, [doc?.id])
  function followNote(target, offset) {
    if (target.id === doc.id) jump(view.current, offset)
    else {
      pendingJump.current = { id: target.id, offset }
      visit(project.id, target.id)
    }
  }
  const agent = useRef(null)
  const [command, setCommand] = useState(null)
  // An external delete can change the current document without a tree click.
  useLayoutEffect(() => {
    setCommand(null)
  }, [editorKey])
  useLayoutEffect(() => {
    if (target?.noteId && (!targetNote || targetNote.path !== target.path || targetNote.conflict?.removed)) {
      setMenu('')
      setTarget(null)
    }
  }, [target, targetNote?.path, targetNote?.conflict?.removed])
  useEffect(() => {
    if (new URLSearchParams(location.search).has('commands')) {
      const pos = view.current.state.doc.line(5).to
      setCommand({ kind: 'markdown', from: pos, to: pos, manual: true, query: '' })
    }
  }, [])
  function ask(action, range, prompt) {
    if (innerWidth < dockBoth) setLeft(false)
    setRight(true)
    agent.current?.open(action, range, prompt)
  }
  function openPicture(range) {
    imageRange.current = range
    setMenu('picture')
  }
  function openCommands(kind) {
    const v = view.current
    const { from, to } = v.state.selection.main
    setCommand({ kind, from, to, manual: true, query: '' })
  }
  const timer = useRef()
  const body = doc?.text ?? ''
  const wordcount =
    isMarkdown && (body.replace(/!\[.*?\]\(.*?\)/g, '').match(/[\p{Script=Han}]|[a-zA-Z0-9]+/gu) || []).length
  const headings = useMemo(() => (tree ? [] : outline(body, type)), [tree, body, type])
  function notify(message, undo) {
    setNotice({ message, undo })
    clearTimeout(timer.current)
    timer.current = setTimeout(() => setNotice(''), undo ? 8000 : 2200)
  }
  useLayoutEffect(() => {
    if (settings || !previousInput.current) return
    previousInput.current.focus({ preventScroll: true })
    previousInput.current = null
  }, [settings])
  function openSettings(section = 'preferences', shortcutGroup) {
    previousInput.current = document.activeElement.closest('.cm-content, .composer textarea')
    setMenu('')
    setCommand(null)
    setSettings({ section, layout, shortcutGroup })
    if (innerWidth < dockTree) setLeft(false)
  }
  function leaveSettings() {
    if (!settings) return
    // Keep the page in place while picking a layout. Apply panel changes on return.
    if (settings.layout !== layout) changeLayout(settings.layout)
    else setSettings(null)
  }
  function compareLayouts() {
    leaveSettings()
    setCompare(true)
    setMenu('')
  }
  function changeLayout(code) {
    setSettings(null)
    setLayout(code)
    setMenu('')
    setTree(code !== 'C')
    setLeft(code !== 'B' && innerWidth >= dockTree)
    setRight(code === 'A' && innerWidth >= dockBoth)
    if (compare || initial) {
      const u = new URL(location.href)
      u.searchParams.set('variant', code)
      try {
        history.replaceState(null, '', u)
      } catch {}
    }
  }
  function cycle(direction) {
    changeLayout(variants[(variants.indexOf(layout) + direction + 3) % 3])
  }
  function dismissNavigation(reset = true) {
    setCommand(null)
    setMenu('')
    setQuery('')
    if (reset) setSelection(start)
  }
  function visit(id, noteId, move = 0) {
    leaveSettings()
    workspace.visit(id, noteId, move)
    dismissNavigation(id !== project.id || noteId !== project.current)
  }
  function reveal(id) {
    requestAnimationFrame(() => {
      document.querySelector('[data-note-id="' + id + '"]')?.scrollIntoView({ block: 'nearest' })
    })
  }
  async function moveNote(project, folder) {
    const message = await workspace
      .moveNote(owner, targetNote, project, folder)
      .catch((e) => e.message || String(e))
    if (message) return message
    close()
    reveal(targetNote.id)
    notify('已移至 ' + [project.name, folder].filter(Boolean).join(' / '))
  }
  async function deleteNote() {
    const wasOpen = doc?.id === targetNote.id
    let receipt
    try {
      receipt = await workspace.deleteNote(owner, targetNote)
    } catch (e) {
      return setError(e.message || String(e))
    }
    dismissNavigation(wasOpen)
    notify('已删除「' + targetNote.filename + '」', {
      kind: 'delete',
      receipt,
      ownerId: owner.id,
      note: targetNote,
      position: owner.files.indexOf(targetNote),
      wasOpen,
    })
  }
  async function undoAction() {
    if (notice.undo.kind === 'closeProject') return reopenProject(workspace.lastClosed.wasActive)
    let restored
    try {
      restored = await workspace.restoreNote(notice.undo)
    } catch (e) {
      return notify(e.message || String(e))
    }
    if (notice.undo.wasOpen) dismissNavigation()
    reveal(restored.id)
    notify('已恢复「' + restored.filename + '」')
  }
  function reopenProject(activate) {
    if (desktop) return importProject(null, workspace.lastClosed.owner.preferenceKey.slice('desktop:'.length))
    if (activate) leaveSettings()
    const restored = workspace.reopenProject(activate)
    dismissNavigation(activate)
    setTree(true)
    notify('已重新打开「' + restored.name + '」')
  }
  function openLocalProject() {
    if (loading) return
    if (desktop || window.paperIsleDesktop) return importProject()
    picker.current.click()
  }
  async function reloadProject(owner) {
    const id = owner?.nativeId
    if (!id || refreshing.has(id)) return
    setRefreshing((current) => new Set(current).add(id))
    try {
      const changes = await refreshProject(id)
      const skipped = changes.find((change) => change.kind === '跳过')
      notify('已重新读取「' + owner.name + '」' + (skipped ? '，跳过 ' + skipped.path : ''))
    } catch (e) {
      notify('重新读取「' + owner.name + '」失败，' + String(e.message || e))
    } finally {
      setRefreshing((current) => {
        const next = new Set(current)
        next.delete(id)
        return next
      })
    }
  }
  async function importProject(event, recentId) {
    const entries = event && Array.from(event.target.files)
    if (event) event.target.value = ''
    setLoading(true)
    try {
      const spec = desktop
        ? await desktop.openProject(recentId, (id) => {
            refreshProject(id, true).catch((e) => notify('项目自动更新失败，' + String(e.message || e)))
          })
        : entries
          ? await readDirectory(entries)
          : await readDesktopProject(window.paperIsleDesktop)
      if (!spec) return
      leaveSettings()
      workspace.addProject(spec)
      dismissNavigation()
      setTree(true)
      if (innerWidth >= dockTree && (!right || innerWidth >= dockBoth)) setLeft(true)
      if (spec.watching === false) return notify('文件监听不可用，可按 ⌘ R 重新读取项目')
      notify(
        spec.skipped
          ? '已打开 ' +
              spec.notes.length +
              ' 个文件，跳过 ' +
              spec.skipped +
              (desktop ? ' 个无法读取或过大的文件或目录' : ' 个非 UTF-8 文件')
          : spec.notes.length
            ? '已打开 ' + spec.notes.length + (desktop ? ' 个文件' : ' 个文件，原文件保持不变')
            : '目录中没有 Markdown、YAML 或 XML 文件',
      )
    } catch (error) {
      notify(
        error instanceof DOMException ? '文件读取失败，请重新选择项目目录' : error.message || String(error),
      )
    } finally {
      setLoading(false)
    }
  }
  const editing = useRef()
  editing.current = { project: project?.id, doc: doc?.id }
  function attachImages(batch) {
    const paths = workspace.attachImages(batch)
    // Insert immediately and keep typing while the original project saves its own files.
    if (project.writeImage) {
      const original = view.current
      let pasted
      // The caller dispatches the paste synchronously after reserving names.
      queueMicrotask(() => {
        pasted = original.state.doc
      })
      if (desktop) setWriting((count) => count + batch.length)
      for (const [index, { file, name }] of batch.entries()) {
        file
          .arrayBuffer()
          .then((buffer) => project.writeImage(name, new Uint8Array(buffer), project.storage.folder))
          .then((result) => {
            if (result?.uploadFailed) return notify('上传失败，图片已保存在 ' + project.storage.folder + '/')
            if (!result?.url || !result.url.startsWith(project.storage.base + '/')) return
            const live =
              editing.current.doc === doc.id && editing.current.project === project.id && !!view.current
            if (live) {
              const samePaste = view.current === original && pasted === original.state.doc
              applyUpload(view.current, paths[index], result.url, samePaste)
              if (samePaste) pasted = original.state.doc
            }
            workspace.finishUpload(paths[index], result.url, file, live)
          })
          .catch(() => {
            notify('「' + project.name + '」保存图片失败，请另存原图')
          })
          .finally(() => {
            if (desktop) setWriting((count) => count - 1)
          })
      }
    }
    return paths
  }
  async function create(e) {
    e.preventDefault()
    try {
      await submitEntry()
    } catch (error) {
      setError(error.message || String(error))
    }
  }
  async function submitEntry() {
    const name = query.trim()
    if (!name) return
    if (/[/\\]/.test(name) || name === '.' || name === '..')
      return setError('名称中不能包含路径分隔符或使用 . 和 ..')
    if (menu === 'rename') {
      const message = targetNote
        ? await workspace.renameNote(owner, targetNote, name)
        : await workspace.rename(owner, destination, name)
      if (message) return setError(message)
      close()
      return
    }
    const message = await workspace.createEntry(owner, menu, destination, name)
    if (message) return setError(message)
    setTree(true)
    setMenu('')
    setQuery('')
    if (menu === 'new') {
      leaveSettings()
      dismissNavigation()
      requestAnimationFrame(() => {
        const editor = view.current
        if (!editor) return
        editor.dispatch({ selection: { anchor: editor.state.doc.length } })
        editor.focus()
      })
    }
  }
  async function closeProject(owner, save = false) {
    try {
      if (save) {
        for (const file of owner.files.filter(dirty)) await workspace.save(owner, file)
      }
      if (owner.nativeId) await desktop.close(owner.nativeId)
      workspace.closeProject(owner)
      dismissNavigation(owner.id === project.id)
      setTarget(null)
      notify('已关闭「' + owner.name + '」', { kind: 'closeProject' })
    } catch (e) {
      setError(e.message || String(e))
    }
  }
  function treeAction(owner, path, type, anchor) {
    if (type === 'refresh') {
      setMenu('')
      return reloadProject(owner)
    }
    if (type === 'closeProject') {
      if (desktop && writing) {
        setMenu('')
        return notify('图片正在写入，完成后再关闭项目')
      }
      if (owner.files.some(dirty)) return modal('closeDirty', '', owner)
      return closeProject(owner)
    }
    modal(type, path, owner, anchor)
    setCommand(null)
  }
  function modal(type, folder = doc?.folder || '', owner = project, anchor) {
    const note = owner?.files.find((file) => file.path === folder)
    setTarget(owner ? { id: owner.id, path: folder, anchor, noteId: note?.id } : null)
    // When the basename has its own recognized suffix, show the whole name to disambiguate.
    const basename = note ? stem(note.filename) : leafOf(folder) || owner?.name
    const initialName = note && fileType(basename) ? note.filename : basename
    setQuery(type === 'rename' ? initialName : '')
    setResult(0)
    setError('')
    setMenu(type)
    setDestination(folder)
  }
  async function download(copy = false) {
    if (!doc) return
    const link = document.createElement('a')
    // Async uploads can finish between a CodeMirror edit and React's next render.
    const text = view.current?.state.doc.toString() ?? doc.text
    if (project.nativeId) {
      setMenu('')
      try {
        if (copy === true) {
          const name = stem(doc.filename) + ' 副本' + extension(doc.filename)
          if (await desktop.exportFile(name, downloadBlob({ ...doc, text }))) notify('已另存副本')
        } else {
          await workspace.save(project, doc, text)
          notify('已保存「' + doc.filename + '」')
        }
      } catch (e) {
        notify(e.message || String(e))
      }
      return
    }
    link.href = URL.createObjectURL(downloadBlob({ ...doc, text }))
    link.download = doc.filename
    link.click()
    setTimeout(() => URL.revokeObjectURL(link.href), 5000)
    setMenu('')
  }
  function toggleLeft() {
    if (innerWidth < dockBoth) setRight(false)
    setLeft(!left)
  }
  function toggleRight() {
    if (innerWidth < dockBoth) setLeft(false)
    setRight(!right)
  }
  useEffect(() => {
    const resize = () => {
      const width = previousWidth.current
      if (width === innerWidth) return
      if (innerWidth < dockTree && width >= dockTree) setLeft(false)
      if (
        (innerWidth < dockBoth && width >= dockBoth && left) ||
        (innerWidth < dockAgent && width >= dockAgent)
      )
        setRight(false)
      if (menu === 'treeMenu') setMenu('')
      previousWidth.current = innerWidth
    }
    const keypress = (e) => {
      if (e.defaultPrevented || e.isComposing) return
      if (e.key === 'Escape') {
        if (menu) setMenu('')
        else if (settings) leaveSettings()
        else if (compare) setCompare(false)
        else if (innerWidth < dockAgent && right && doc) setRight(false)
        else if (innerWidth < dockTree) setLeft(false)
      }
      if (e.metaKey || e.ctrlKey) {
        if (e.key === ',' && !menu) {
          e.preventDefault()
          if (!settings) openSettings()
        }
        if (e.key === 'k' && !settings) {
          e.preventDefault()
          if (project) modal('search')
        }
        if (desktop && e.key.toLowerCase() === 'r' && !e.altKey && !e.shiftKey) {
          e.preventDefault()
          if (!e.repeat && !menu && !settings) reloadProject(project)
        }
        if (desktop && e.key.toLowerCase() === 'o' && !menu) {
          e.preventDefault()
          openLocalProject()
        }
        if (desktop && e.key.toLowerCase() === 'n' && project && !menu && !settings) {
          e.preventDefault()
          modal('new')
        }
        if (e.key.toLowerCase() === 's') {
          e.preventDefault()
          if (!settings && !dialog) download(e.shiftKey)
        }
      }
      if (compare && !settings && !menu && !e.target.closest('input,textarea,[contenteditable]')) {
        if (e.key === 'ArrowRight') cycle(1)
        if (e.key === 'ArrowLeft') cycle(-1)
      }
    }
    const nativeMenu = ({ detail }) => {
      if (!desktop || dialog || loading) return
      if (detail === 'open') return openLocalProject()
      if (detail === 'settings') return openSettings()
      if (settings || !project) return
      if (detail === 'refresh') return reloadProject(project)
      if (detail === 'new' || detail === 'search') modal(detail)
      if (detail === 'save' || detail === 'copy-file') download(detail === 'copy-file')
    }
    window.addEventListener('paper-menu', nativeMenu)
    window.addEventListener('keydown', keypress)
    window.addEventListener('resize', resize)
    return () => {
      window.removeEventListener('paper-menu', nativeMenu)
      window.removeEventListener('keydown', keypress)
      window.removeEventListener('resize', resize)
    }
  })
  const search = query.trim().toLowerCase()
  const matching =
    menu === 'search'
      ? files.filter(
          (f) => !search || f.path.toLowerCase().includes(search) || f.text.toLowerCase().includes(search),
        )
      : []
  useLayoutEffect(() => {
    if (menu === 'search' && result >= matching.length) setResult(0)
  }, [menu, result, matching.length])
  const close = () => setMenu('')
  const noun = targetNote && fileType(targetNote.filename) !== 'markdown' ? '文件' : '笔记'
  const dialog = {
    closeDirty: owner && ['关闭项目前保存更改？', Save],
    search: ['搜索 · ' + project?.name, Search],
    new: ['新建笔记', FilePlus2, '笔记名称'],
    folder: ['新建文件夹', FolderPlus, '文件夹名称'],
    move: targetNote && ['移动' + noun, FolderInput],
    delete: targetNote && ['删除' + noun + '？', Trash2],
    rename: targetNote
      ? ['重命名' + noun, PencilLine, noun === '文件' ? '文件名' : '笔记名称']
      : destination
        ? ['重命名文件夹', PencilLine, '文件夹名称']
        : ['重命名项目', PencilLine, '项目名称'],
    icon: ['更换图标', Shapes],
  }[menu]
  function layoutOptions() {
    return (
      <>
        {layouts.map(({ code, name }) => (
          <button
            key={code}
            className="layout-choice"
            role="menuitemradio"
            aria-checked={code === (settings?.layout || layout)}
            onClick={() => changeLayout(code)}
          >
            <span className={'diagram diagram-' + code} aria-hidden="true">
              <i />
            </span>
            {name}
            {code === (settings?.layout || layout) && <Check className="tick" size={16} />}
          </button>
        ))}
        <div className="menu-rule" />
        <button className="compare-option" role="menuitem" onClick={compareLayouts}>
          开启布局对比栏 <ArrowRight size={14} />
        </button>
      </>
    )
  }
  const activeSection = headings.findLastIndex((h) => h.index <= selection.from)
  return (
    <Workspace
      layout={layout}
      dark={dark}
      left={left && !settings}
      right={showAgent}
      style={{ '--scale': scale, ...typography.style }}
    >
      <input
        ref={picker}
        hidden
        type="file"
        multiple
        webkitdirectory=""
        aria-label="选择本地项目目录"
        onChange={importProject}
      />
      {!settings && (left || showAgent) && (
        <button
          className="fold-screen"
          aria-label="收起面板"
          onClick={() => {
            setLeft(false)
            setRight(false)
          }}
        />
      )}
      {left && (
        <aside id="library-pane" className={'library' + (settings ? ' hidden' : '')}>
          <header className="topline brand">
            <button
              className="brand-logo"
              title="切换布局"
              aria-haspopup="menu"
              aria-expanded={menu === 'layoutMenu'}
              onClick={() => modal('layoutMenu')}
            >
              <Logo />
              纸屿
              <ChevronDown size={14} />
            </button>
            <div className="fill" />
            <Icon label="收起侧栏" icon={PanelLeftClose} action={toggleLeft} />
          </header>
          {menu === 'layoutMenu' && (
            <>
              <div className="dismiss" onClick={close} />
              <Menu className="layout-menu" label="切换布局" close={close}>
                <b className="menu-label">切换布局</b>
                {layoutOptions()}
              </Menu>
            </>
          )}
          <button className="finder" disabled={!project} onClick={() => modal('search')}>
            <Search size={16} />
            搜索当前项目
            <div className="fill" />
            <kbd>⌘ K</kbd>
          </button>
          <nav className="tabs">
            <button className={tree ? 'active' : ''} onClick={() => setTree(true)}>
              项目
            </button>
            <button className={!tree ? 'active' : ''} disabled={!project} onClick={() => setTree(false)}>
              大纲
            </button>
            <div className="fill" />
            {project?.nativeId && (
              <button
                className="ico refresh-project"
                title="重新读取项目"
                aria-label="重新读取项目"
                aria-keyshortcuts="Meta+R Control+R"
                aria-busy={refreshing.has(project.nativeId)}
                disabled={refreshing.has(project.nativeId)}
                onClick={() => reloadProject(project)}
              >
                <RefreshCw />
              </button>
            )}
            <button
              className="ico open-project"
              title="打开本地项目"
              aria-label="打开本地项目"
              aria-busy={loading}
              disabled={loading}
              onClick={openLocalProject}
            >
              {loading ? <LoaderCircle /> : <FolderInput />}
            </button>
          </nav>
          <div className="file-tree">
            {!project ? (
              <div className="no-results">暂无项目</div>
            ) : tree ? (
              <ProjectTree
                workspace={workspace}
                visit={visit}
                actions={{ open: treeAction, close, target: menu === 'treeMenu' ? target : null }}
              />
            ) : (
              <>
                {!headings.length && (
                  <div className="no-results">
                    {isMarkdown ? '暂无标题' : type === 'yaml' ? '暂无配置项' : '暂无元素'}
                  </div>
                )}
                {headings.map((h, i) => (
                  <button
                    className={'file title-link' + (i === activeSection ? ' active' : '')}
                    style={{ paddingLeft: 12 + h.depth * 16 }}
                    key={h.index}
                    onClick={() => jump(view.current, h.index)}
                  >
                    <span>{h.label}</span>
                  </button>
                ))}
              </>
            )}
          </div>
          <footer className="library-foot">
            <button aria-keyshortcuts="Meta+, Control+," onClick={() => openSettings()}>
              <Settings2 size={17} />
              设置
            </button>
            <div className="fill" />
            <Icon
              label={dark ? '浅色模式' : '深色模式'}
              icon={dark ? Sun : Moon}
              action={() => setDark(!dark)}
            />
          </footer>
        </aside>
      )}
      {settings && (
        <SettingsPage
          agents={agents}
          project={project}
          saveStorage={workspace.saveStorage}
          typography={typography}
          shortcuts={shortcuts}
          shortcutGroup={settings.shortcutGroup}
          section={settings.section}
          layout={settings.layout}
          setLayout={(value) => setSettings({ ...settings, layout: value })}
          dark={dark}
          setDark={setDark}
          scale={scale}
          setScale={setScale}
          hasDocument={!!doc}
          previewDocument={isMarkdown && doc ? { ...doc, images: project.images } : null}
          onPaletteApplied={() => {
            leaveSettings()
            notify('配色已应用到「' + project.name + '」')
          }}
          onBack={leaveSettings}
          onCompare={compareLayouts}
        />
      )}
      {/* Keep the editor mounted so a round trip retains undo history and scroll position. */}
      <main className={'writing' + (settings ? ' hidden' : '')} {...typography.appearance}>
        <header className="topline doc-top">
          {!left && !settings && <Icon label="打开笔记侧栏" icon={PanelLeft} action={toggleLeft} />}
          {project && (
            <div className="history-nav">
              <Icon
                label="后退"
                icon={ChevronLeft}
                disabled={pointer <= 0}
                action={() => visit(project.id, trail[pointer - 1], -1)}
              />
              <Icon
                label="前进"
                icon={ChevronRight}
                disabled={pointer >= trail.length - 1}
                action={() => visit(project.id, trail[pointer + 1], 1)}
              />
            </div>
          )}
          {project && (
            <div className="path" title={doc ? project.name + '/' + doc.path : project.name}>
              {doc && (
                <>
                  <span className="project-breadcrumb">{project.name}</span>
                  <ChevronRight size={13} />
                </>
              )}
              {doc?.folder && (
                <>
                  <span className="folder-breadcrumb">{doc.folder.split('/').join('  /  ')}</span>
                  <ChevronRight size={13} />
                </>
              )}
              <strong>{doc?.filename || project.name}</strong>
              {dirty(doc) && <span title="有未保存的更改" className="unsaved-dot" />}
            </div>
          )}
          <div className="fill" />
          {doc &&
            (isMarkdown ? (
              <Icon
                label={source ? '即时渲染' : 'Markdown 源码'}
                icon={FileCode2}
                active={source}
                action={() => setSource(!source)}
              />
            ) : (
              <span className={'format-tag type-' + type}>
                <FileIcon type={type} size={15} />
                {formats[type].name}
              </span>
            ))}
          <button
            className={'ico more-trigger' + (menu === 'more' ? ' on' : '')}
            title="更多操作"
            aria-label="更多操作"
            aria-haspopup="menu"
            aria-expanded={menu === 'more'}
            onClick={() => modal('more')}
          >
            <Ellipsis />
          </button>
          {doc && !right && (
            <button className="summon" onClick={toggleRight}>
              <Sparkles size={16} />
              Agent
            </button>
          )}
          {menu === 'more' && (
            <Menu className="more-actions" label="更多操作" close={close}>
              {project && (
                <button role="menuitem" onClick={() => modal('new')}>
                  <FilePlus2 />
                  新建笔记
                </button>
              )}
              {doc && (
                <button role="menuitem" onClick={download}>
                  {desktop ? <Save /> : <Download />}
                  {desktop ? '保存' : '下载 ' + formats[type].name} <kbd>⌘ S</kbd>
                </button>
              )}
              {desktop && doc && (
                <button role="menuitem" onClick={() => download(true)}>
                  <Download />
                  另存副本 <kbd>⇧ ⌘ S</kbd>
                </button>
              )}
              {workspace.lastClosed && (
                <button
                  role="menuitem"
                  title={workspace.lastClosed.owner.name}
                  onClick={() => reopenProject(true)}
                >
                  <Undo2 />
                  重新打开上个项目
                </button>
              )}
              <div className="menu-rule" />
              <button role="menuitem" onClick={() => openSettings('layout')}>
                <Columns3 />
                切换布局
              </button>
              <button role="menuitem" onClick={() => openSettings()}>
                <Settings2 />
                显示设置
              </button>
            </Menu>
          )}
        </header>
        {doc ? (
          <>
            {doc.conflict && (
              <div className="disk-conflict" role="alert">
                <span>
                  {doc.conflict.removed
                    ? '磁盘文件已删除，当前内容仍保留在编辑器中。'
                    : '磁盘已有新版本，已保留你的草稿。'}
                </span>
                <button onClick={() => download(true)}>另存副本</button>
                {doc.conflict.note && (
                  <button onClick={() => workspace.loadDiskCopy(project, doc)} title="载入后可撤销">
                    载入磁盘版本
                  </button>
                )}
              </div>
            )}
            <Journal
              key={editorKey}
              chat={chat}
              text={body}
              widths={doc.tableWidths}
              folded={doc.codeFolds}
              cover={doc.cover}
              doc={doc}
              project={project}
              onNavigate={followNote}
              notify={notify}
              attachImages={attachImages}
              type={type}
              source={source}
              onEdit={update}
              viewRef={view}
              onSelect={setSelection}
              onCommand={setCommand}
              ask={ask}
              search={(text) => {
                modal('search')
                setQuery(text)
              }}
              picture={openPicture}
              shortcuts={shortcuts.prefs}
            />
            <footer className="status">
              {isMarkdown ? (
                <button title="点击切换源码和即时渲染" onClick={() => setSource(!source)}>
                  <Code2 size={15} />
                  {source ? '源码模式' : '即时渲染'}
                </button>
              ) : (
                <span className="code-mode">
                  <Code2 size={15} />
                  {formats[type].name} 源码
                </span>
              )}
              <span className="status-rule" />
              {isMarkdown ? <span>{wordcount} 字</span> : <span>缩进 2 空格</span>}
              <span className="line-counter">
                第 {selection.line} 行，第 {selection.col} 列
              </span>
              <div className="fill" />
              {isMarkdown && (
                <button
                  className="command-launch"
                  title={'Markdown 语法 · ' + shortcuts.prefs.markdown}
                  aria-label="Markdown 快捷命令"
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={() => openCommands('markdown')}
                >
                  <kbd>{shortcuts.prefs.markdown}</kbd>语法
                </button>
              )}
              <button
                className="command-launch"
                title={'AI 助手 · ' + shortcuts.prefs.ai}
                aria-label="AI 快捷命令"
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => openCommands('ai')}
              >
                <kbd>{shortcuts.prefs.ai}</kbd>AI
              </button>
              {desktop && (
                <button onClick={() => download()} title="保存当前文件 ⌘ S" className="save-status">
                  {dirty(doc) ? '未保存' : '已保存'}
                </button>
              )}
              <span className="encoding">UTF-8</span>
              <Icon
                label={layout === 'B' ? '退出专注模式' : '专注模式'}
                icon={layout === 'B' ? Minimize : Maximize}
                action={() => changeLayout(layout === 'B' ? 'A' : 'B')}
              />
            </footer>
          </>
        ) : project ? (
          <div className="empty-project">
            <Folder size={35} />
            <h2>{project.name}</h2>
            <p>{files.length ? '从项目栏选择一个文件' : '这个项目里还没有可编辑的文件'}</p>
            <button onClick={() => modal('new')}>
              <FilePlus2 size={16} />
              {files.length ? '新建笔记' : '新建第一篇笔记'}
            </button>
          </div>
        ) : (
          <div className="empty-project no-project">
            <Logo />
            <h2>{desktop ? '纸屿' : '尚未打开项目'}</h2>
            <p>{desktop ? '选择一个本地文件夹，开始写作。' : '选择本地文件夹，继续写作。'}</p>
            <button disabled={loading} onClick={openLocalProject}>
              <FolderInput size={16} />
              {loading ? '读取中…' : '选择文件夹'}
              {desktop && <kbd>⌘ O</kbd>}
            </button>
            {desktop && recent.length > 0 && (
              <div className="recent-projects">
                <h3>最近打开</h3>
                {recent.slice(0, 5).map((item) => (
                  <button key={item.id} disabled={loading} onClick={() => importProject(null, item.id)}>
                    <Folder size={16} />
                    <span>{item.name}</span>
                    <small>{item.parent}</small>
                  </button>
                ))}
              </div>
            )}
          </div>
        )}
      </main>
      {doc && (
        <div id="agent-pane" className={'agent-wrap' + (showAgent ? '' : ' hidden')}>
          <Agent
            ref={agent}
            trigger={shortcuts.prefs.ai}
            promptOverrides={shortcuts.prefs.prompts}
            key={editorKey}
            visible={showAgent}
            chat={chat}
            projectId={project.nativeId}
            onNavigate={followNote}
            notify={notify}
            prefs={agents}
            openSettings={() => openSettings('agents')}
            save={() => workspace.save(project, doc)}
            visitFile={(path) => {
              const note = files.find((f) => f.path === path)
              if (note) visit(project.id, note.id)
            }}
            doc={doc}
            selection={selection}
            viewRef={view}
            files={files}
            onClose={toggleRight}
          />
        </div>
      )}
      {menu === 'treeMenu' && (
        <TreeMenu
          key={owner.id + '/' + target.path}
          project={owner}
          refreshing={refreshing.has(owner.nativeId)}
          path={target.path}
          note={targetNote}
          anchor={target.anchor}
          close={close}
          choose={(type) => treeAction(owner, target.path, type)}
        />
      )}
      {menu === 'more' && <div className="dismiss" onClick={() => setMenu('')} />}
      {dialog && (
        <Dialog kind={menu} title={dialog[0]} icon={dialog[1]} close={close}>
          {menu === 'closeDirty' ? (
            <>
              <p>
                「{owner.name}」有 {owner.files.filter(dirty).length} 个文件尚未保存。
              </p>
              {error && <small role="alert">{error}</small>}
              <div className="dialog-actions">
                <button onClick={() => closeProject(owner)}>放弃更改</button>
                <button onClick={close}>取消</button>
                <button data-autofocus onClick={() => closeProject(owner, true)}>
                  全部保存
                </button>
              </div>
            </>
          ) : menu === 'search' ? (
            <>
              <div className="field">
                <input
                  data-autofocus
                  aria-label="搜索笔记"
                  placeholder="查找文件名、路径或正文"
                  value={query}
                  onChange={(e) => {
                    setQuery(e.target.value)
                    setResult(0)
                  }}
                  onKeyDown={(e) => {
                    if (e.nativeEvent.isComposing || !matching.length) return
                    if (e.key === 'Enter') {
                      e.preventDefault()
                      visit(project.id, matching[result].id)
                    }
                    if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
                      e.preventDefault()
                      const i = (result + matching.length + (e.key === 'ArrowUp' ? -1 : 1)) % matching.length
                      setResult(i)
                      e.target
                        .closest('.dialog')
                        .querySelectorAll('.results button')
                        [i].scrollIntoView({ block: 'nearest' })
                    }
                  }}
                />
                {query && (
                  <button
                    className="ico"
                    aria-label="清空搜索"
                    onClick={(e) => {
                      setQuery('')
                      setResult(0)
                      e.currentTarget.previousElementSibling.focus()
                    }}
                  >
                    <X />
                  </button>
                )}
              </div>
              <div className="results">
                {matching.map((file, i) => (
                  <button
                    key={file.path}
                    title={file.path}
                    data-active={i === result}
                    onPointerMove={() => setResult(i)}
                    onClick={() => visit(project.id, file.id)}
                  >
                    <FileIcon filename={file.filename} />
                    <strong>{file.filename}</strong>
                    <span>{file.folder || '根目录'}</span>
                  </button>
                ))}
                {!matching.length && <div className="no-results">没有找到文件</div>}
              </div>
            </>
          ) : menu === 'move' ? (
            <MoveNote
              projects={workspace.projects}
              owner={owner}
              note={targetNote}
              move={moveNote}
              close={close}
            />
          ) : menu === 'delete' ? (
            <DeleteNote error={error} owner={owner} note={targetNote} remove={deleteNote} close={close} />
          ) : menu === 'icon' ? (
            <IconPicker
              project={owner}
              path={destination}
              close={close}
              save={(icon) => {
                workspace.setIcon(owner, destination, icon)
                close()
              }}
            />
          ) : (
            <form onSubmit={create}>
              <label htmlFor="entry-name">{dialog[2]}</label>
              <div className={'field' + (error ? ' invalid' : '')}>
                <input
                  id="entry-name"
                  data-autofocus
                  autoComplete="off"
                  aria-invalid={!!error}
                  aria-describedby={error ? 'entry-error' : undefined}
                  placeholder={'输入' + dialog[2]}
                  value={query}
                  onChange={(e) => {
                    setError('')
                    setQuery(e.target.value)
                  }}
                />
                {(menu === 'new' || targetNote) && !typedType && (
                  <span className="extension">{targetNote ? extension(targetNote.filename) : '.md'}</span>
                )}
              </div>
              {error && (
                <small id="entry-error" role="alert">
                  {error}
                </small>
              )}
              {menu === 'rename' ? (
                <small className="project-note">
                  {targetNote && typedType && typedType !== fileType(targetNote.filename)
                    ? '将按 ' + formats[typedType].name + ' 打开，文件内容保持原样。'
                    : owner.nativeId && destination
                      ? '将同步修改磁盘上的名称，文档中的相对链接需要手动更新。'
                      : '仅修改当前窗口中的名称，磁盘上的内容保持不变。'}
                </small>
              ) : (
                <DirectoryField
                  project={owner}
                  value={destination}
                  onChange={(path) => {
                    setError('')
                    setDestination(path)
                  }}
                />
              )}
              <div className="dialog-actions">
                <button type="button" onClick={close}>
                  取消
                </button>
                <button type="submit" disabled={!query.trim()}>
                  {menu === 'rename' ? '确定' : '创建'}
                </button>
              </div>
            </form>
          )}
        </Dialog>
      )}
      {compare && !settings && (
        <div className="compare">
          <Icon label="上个布局" icon={ArrowLeft} action={() => cycle(-1)} />
          {layout} · {layouts[variants.indexOf(layout)].name}
          <Icon label="下个布局" icon={ArrowRight} action={() => cycle(1)} />
          <Icon label="关闭对比栏" icon={X} action={() => setCompare(false)} />
        </div>
      )}
      {menu === 'picture' && doc && (
        <PictureDialog
          view={view.current}
          range={imageRange.current}
          doc={doc}
          images={project.images}
          storage={project.storage}
          projectHasCloud={!!project.saveStorage}
          close={close}
          attachImages={attachImages}
        />
      )}
      {command && view.current && (
        <CommandMenu
          key={command.kind}
          type={type}
          view={view.current}
          range={command}
          close={setCommand}
          ask={ask}
          picture={openPicture}
          prefs={shortcuts.prefs}
          settings={() => openSettings('commands', command.kind)}
        />
      )}
      {notice && (
        <div className="notice" role="status">
          <span>{notice.message}</span>
          {notice.undo && (
            <button onClick={undoAction}>
              <Undo2 size={14} />
              撤销
            </button>
          )}
        </div>
      )}
    </Workspace>
  )
}
createRoot(document.getElementById('app')).render(<App />)
