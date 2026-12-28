import { useState, useRef, useCallback, useLayoutEffect } from 'react'
import { flushSync } from 'react-dom'
import { desktop, dirty } from './desktop'
import { isLocalImage, imageFolder, imageLink, imageType } from './project-images'
import { defaults, validateStorage } from './image-preferences'
import { uploadEdit } from './upload-result'
import { samples } from './notes'
import { fileType, extension, stem, withExtension } from './formats'

const joinPath = (folder, name) => (folder ? folder + '/' + name : name)
export const parentOf = (path) => path.slice(0, Math.max(0, path.lastIndexOf('/')))
export const leafOf = (path) => path.slice(path.lastIndexOf('/') + 1)

function parents(folder) {
  const paths = []
  for (let path = folder; path; path = parentOf(path)) paths.unshift(path)
  return paths
}
function expand(project, folder) {
  return Array.from(new Set([...project.expanded, ...parents(folder)]))
}
let nextNoteId = 1
function documentFile(project, folder, filename, text, cover = false) {
  return { id: nextNoteId++, project, folder, filename, path: joinPath(folder, filename), text, cover }
}
let nextProjectId = 1
function makeProject(
  {
    name,
    preferenceKey = 'sample:' + name,
    notes = [],
    nativeId,
    folders: directories = [],
    images = new Map(),
    writeImage,
    saveStorage,
    testStorage,
    storage,
    icon = 'folder',
    expanded = [],
  },
  open = true,
) {
  const files = notes.map((n) => ({
    ...documentFile(name, n.folder, n.filename || n.name + '.md', n.text, n.cover),
    eol: n.eol,
    bom: n.bom,
    ...(nativeId && { version: n.version, savedText: n.text }),
  }))
  const folders = Array.from(new Set([...directories, ...files.flatMap((f) => parents(f.folder))]))
  if (!storage && !writeImage) {
    try {
      storage = validateStorage(JSON.parse(localStorage.getItem('paper-isle.images.' + preferenceKey)))
    } catch {}
  }
  storage ||= defaults
  const managed = new Set([imageFolder, storage.folder])
  for (const path of images.keys()) {
    const folder = parentOf(path)
    if (managed.has(folder) || /^image-\d{8}-\d{6}-[0-9a-f]{8}/i.test(leafOf(path)))
      for (const part of parents(folder)) if (!folders.includes(part)) folders.push(part)
  }
  const current = open ? files[0]?.id : undefined
  const defaultIcon = {
    shape: icon,
    tone: { mountain: 'violet', design: 'blue', book: 'green' }[icon] || 'amber',
  }
  return {
    id: nextProjectId++,
    agentChats: nativeId ? new Map() : null,
    nativeId,
    preferenceKey,
    name,
    defaultIcon,
    icon: defaultIcon,
    folderIcons: new Map(),
    images,
    writeImage,
    saveStorage,
    testStorage,
    storage,
    files,
    folders,
    current,
    open,
    expanded,
    trail: current ? [current] : [],
    pointer: 0,
  }
}

// The desktop host retains the directory handle. Only a project token and
// project-relative files cross the boundary into the editor.
export async function readDesktopProject(host) {
  const result = await host.openProject()
  if (!result) return null
  const { id, name, entries } = result
  const spec = await readProject(
    name,
    entries.map(({ path, bytes, type }) => ({
      path,
      file: new File([bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes)], leafOf(path), {
        type: type || imageType(path),
      }),
    })),
    (filename, bytes) => host.writeImage(id, filename, bytes),
  )
  return {
    ...spec,
    storage: result.storage,
    saveStorage: host.saveStorage && ((config, keys) => host.saveStorage(id, config, keys)),
    testStorage: host.testStorage && ((config, keys) => host.testStorage(id, config, keys)),
  }
}

export function readDirectory(entries) {
  const name = entries[0]?.webkitRelativePath?.split('/')[0]
  const files = entries.map((file) => ({ file, path: file.webkitRelativePath.split('/').slice(1).join('/') }))
  return readProject(name, files)
}

async function readProject(name, files, writeImage) {
  if (!name) throw new Error('没有可读取的项目目录')
  const entriesByPath = []
  const images = new Map()
  for (const { path, file } of files) {
    if (!path || path.split('/').some((p) => p.startsWith('.') || p === 'node_modules')) continue
    if (fileType(file.name)) entriesByPath.push({ file, path })
    else if (isLocalImage(file)) images.set(path, file)
  }
  const readme = ({ path }) => fileType(path) === 'markdown' && stem(path).toLowerCase() === 'readme'
  entriesByPath.sort((a, b) => {
    return Number(readme(b)) - Number(readme(a)) || a.path.localeCompare(b.path, 'zh-CN', { numeric: true })
  })
  const notes = []
  const decoder = new TextDecoder('utf-8', { ignoreBOM: true, fatal: true })
  let skipped = 0
  for (const { file, path } of entriesByPath) {
    const bytes = await file.arrayBuffer()
    let raw
    try {
      raw = decoder.decode(bytes)
    } catch (error) {
      if (!(error instanceof TypeError)) throw error
      skipped++
      continue
    }
    const bom = raw.startsWith('\ufeff')
    const eol = raw.match(/\r\n?|\n/)?.[0]
    const text = raw.slice(bom ? 1 : 0).replace(/\r\n?/g, '\n')
    notes.push({ folder: parentOf(path), filename: file.name, text, bom, eol })
  }
  // webkitdirectory hides the absolute directory. Use the original relative paths
  // only, never file contents or runtime project IDs. Renaming in the UI keeps the key.
  const paths = entriesByPath.map(({ path }) => path).sort()
  const identity = new TextEncoder().encode([name, ...paths].join('\0'))
  const digest = await crypto.subtle?.digest('SHA-256', identity)
  const preferenceKey = digest ? 'local:' + Array.from(new Uint8Array(digest)).join('.') : 'local:' + name
  return {
    name,
    preferenceKey,
    notes,
    images,
    writeImage,
    skipped,
    expanded: parents(notes[0]?.folder),
  }
}

function hasPath(project, path) {
  return project.folders.includes(path) || project.files.some((file) => file.path === path)
}

function availableName(projects, base) {
  let name = base
  for (let i = 2; projects.some((p) => p.name === name); i++) name = base + ' (' + i + ')'
  return name
}

function namedProject(project, name) {
  if (name === project.name) return project
  return { ...project, name, files: project.files.map((file) => ({ ...file, project: name })) }
}

function openNote(p, noteId, move = 0) {
  const file = p.files.find((f) => f.id === noteId)
  if (!file) return p
  const next = { ...p, open: true, expanded: expand(p, file.folder) }
  if (noteId === p.current) return next
  const trail = move ? p.trail : [...p.trail.slice(0, p.pointer + 1), noteId]
  return { ...next, current: noteId, trail, pointer: move ? p.pointer + move : trail.length - 1 }
}

// History contains stable note IDs. Removing a note can join two visits to the same page.
function withoutNote(p, noteId) {
  const files = p.files.filter((f) => f.id !== noteId)
  const trail = []
  let pointer = 0
  p.trail.forEach((id, index) => {
    if (id === noteId) return
    if (trail.at(-1) !== id) trail.push(id)
    if (index <= p.pointer) pointer = trail.length - 1
  })
  return { ...p, files, trail, pointer, current: trail[pointer] }
}

function loadDisk(file, note) {
  return {
    ...file,
    ...note,
    savedText: note.text,
    conflict: null,
    diskRevision: (file.diskRevision || 0) + 1,
  }
}

function mergeSnapshot(project, snapshot, versions) {
  const incoming = new Map(snapshot.notes.map((note) => [note.path, note]))
  const removed = new Set(snapshot.removed)
  const moved = new Map(Object.entries(snapshot.moved || {}))
  const unavailable = new Set(snapshot.unavailable)
  const skipped = (path) => unavailable.size && parents(path).some((parent) => unavailable.has(parent))
  const files = []
  const previous = project.files.find((file) => file.id === project.current)
  for (const original of project.files) {
    let file = original
    const to = moved.get(file.path)
    if (removed.has(file.path) && incoming.has(to) && !(to in versions)) {
      file = { ...file, path: to, folder: parentOf(to), filename: leafOf(to) }
    }
    const note = incoming.get(file.path)
    incoming.delete(file.path)
    if (original.version !== versions[original.path]) {
      files.push(original)
    } else if (removed.has(file.path)) {
      const chat = project.agentChats.get(file.id)?.snapshot()
      if (dirty(file) || chat?.busy || chat?.question) {
        files.push({ ...file, conflict: { removed: true } })
      }
    } else if (!note || note.version === file.version) {
      // A move alone does not invalidate an unsaved draft, selection or undo history.
      files.push(file.conflict && !skipped(file.path) ? { ...file, conflict: null } : file)
    } else if (file.text !== file.savedText && file.text !== note.text) {
      files.push({ ...file, conflict: { note } })
    } else {
      files.push(loadDisk(file, note))
    }
  }
  for (const note of incoming.values()) {
    if (!(note.path in versions))
      files.push({
        ...documentFile(project.name, note.folder, note.filename, note.text),
        ...note,
        savedText: note.text,
      })
  }

  const ids = new Set(files.map((file) => file.id))
  const trail = []
  let pointer = 0
  project.trail.forEach((id, index) => {
    if (!ids.has(id)) return
    if (trail.at(-1) !== id) trail.push(id)
    if (index <= project.pointer) pointer = trail.length - 1
  })
  const current = ids.has(project.current) ? project.current : (trail[pointer] ?? files[0]?.id)
  if (current && !trail.length) trail.push(current)
  const active = files.find((file) => file.id === current)

  // A failed subtree scan says nothing about its children. Everywhere else
  // use the directory listing as authoritative, including for deleted images.
  const folders = new Set(snapshot.folders)
  for (const path of project.folders) if (skipped(path)) folders.add(path)
  const expanded = new Set()
  const folderIcons = new Map()
  for (const path of project.expanded) {
    const next = moved.get(path) ?? path
    if (folders.has(next)) expanded.add(next)
  }
  for (const [path, icon] of project.folderIcons) {
    const next = moved.get(path) ?? path
    if (folders.has(next)) folderIcons.set(next, icon)
  }
  if (active && !active.conflict?.removed && active.path !== previous?.path) {
    for (const path of parents(active.folder)) expanded.add(path)
  }
  const images = new Map(snapshot.images)
  for (const [path, source] of project.images) {
    if (!images.has(path) && (typeof source !== 'string' || path.startsWith('https://') || skipped(path)))
      images.set(path, source)
  }
  const sameImages =
    images.size === project.images.size &&
    [...images].every(([path, value]) => project.images.get(path) === value)
  if (
    sameImages &&
    project.folders.length === folders.size &&
    project.folders.every((path) => folders.has(path)) &&
    files.length === project.files.length &&
    files.every((file, i) => file === project.files[i])
  )
    return project
  return {
    ...project,
    files,
    current,
    trail,
    pointer,
    folders: [...folders],
    expanded: [...expanded],
    folderIcons,
    images: sameImages ? project.images : images,
  }
}

export function useProjects() {
  const [projects, setProjects] = useState(() =>
    desktop ? [] : samples.map((s, i) => makeProject(s, i === 0)),
  )
  const latest = useRef(projects)
  useLayoutEffect(() => {
    latest.current = projects
  }, [projects])
  // Serialize scans of the same project. Each subsequent scan sees the
  // versions committed by the previous one, even if two turns finish together.
  const scans = useRef(new Map())
  const pendingNotifications = useRef(new Set())
  const refreshProject = useCallback((nativeId, automatic = false) => {
    // Allow at most one follow-up notification to wait behind a slow scan.
    if (automatic && pendingNotifications.current.has(nativeId)) return Promise.resolve([])
    if (automatic) pendingNotifications.current.add(nativeId)
    const scan = async () => {
      if (automatic) pendingNotifications.current.delete(nativeId)
      const project = latest.current.find((p) => p.nativeId === nativeId)
      if (!project) return []
      // A writing Agent requests its own final scan, including on stop and
      // failure. Do not let an earlier filesystem notification consume its diff.
      if (
        automatic &&
        [...project.agentChats.values()].some((chat) => {
          const last = chat.snapshot().session.at(-1)
          return (
            last &&
            last.options.permission !== 'review' &&
            ['running', 'stopping', 'saving'].includes(last.status)
          )
        })
      )
        return []
      const versions = Object.fromEntries(project.files.map((f) => [f.path, f.version]))
      const snapshot = await desktop.refresh(nativeId, versions)
      const current = latest.current.find((p) => p.nativeId === nativeId)
      if (!current) return []
      // Local rename/create/save operations may finish while native IO is
      // pending. Retry against the new paths instead of applying an old listing.
      if (
        current.images !== project.images ||
        current.folders !== project.folders ||
        current.files.length !== project.files.length ||
        current.files.some((file) => file.version !== versions[file.path])
      )
        return scan()
      flushSync(() =>
        setProjects((all) => {
          const p = all.find((p) => p.nativeId === nativeId)
          if (!p) return all
          const merged = mergeSnapshot(p, snapshot, versions)
          return merged === p ? all : all.map((item) => (item === p ? merged : item))
        }),
      )
      if (snapshot.removed.length) {
        const merged = latest.current.find((p) => p.nativeId === nativeId)
        if (!merged) return []
        const kept = new Set(merged.files.map((f) => f.id))
        for (const id of merged.agentChats.keys()) if (!kept.has(id)) merged.agentChats.delete(id)
      }
      return [
        ...snapshot.notes.map((note) => ({ path: note.path, kind: versions[note.path] ? '更新' : '新增' })),
        ...snapshot.removed.map((path) => ({ path, kind: '删除' })),
        ...(snapshot.skipped ? [{ kind: '跳过', path: snapshot.skipped + ' 个无法读取的项目条目' }] : []),
      ]
    }
    const previous = scans.current.get(nativeId)
    const next = previous ? previous.then(scan, scan) : scan()
    scans.current.set(nativeId, next)
    const release = () => {
      if (scans.current.get(nativeId) === next) scans.current.delete(nativeId)
    }
    next.then(release, release)
    return next
  }, [])
  function loadDiskCopy(owner, file) {
    if (!file.conflict?.note) return
    patch(owner.id, (p) => ({
      ...p,
      files: p.files.map((f) => (f.id === file.id ? loadDisk(f, file.conflict.note) : f)),
    }))
  }
  const [active, setActive] = useState(() => projects[0]?.id)
  const [closed, setClosed] = useState([])
  const lastClosed = closed.at(-1)
  const saving = useRef(new Set())
  const project = projects.find((p) => p.id === active)
  const doc = project?.files.find((file) => file.id === project.current)
  function patch(id, fn) {
    setProjects((all) => all.map((p) => (p.id === id ? fn(p) : p)))
  }
  function visit(id, noteId, move = 0) {
    patch(id, (p) => openNote(p, noteId, move))
    setActive(id)
  }
  function toggleProject(id) {
    patch(id, (p) => ({ ...p, open: !p.open }))
  }
  function toggleFolder(id, path) {
    patch(id, (p) => ({
      ...p,
      expanded: p.expanded.includes(path) ? p.expanded.filter((f) => f !== path) : [...p.expanded, path],
    }))
  }
  function update(text, tableWidths, codeFolds) {
    // The same editor can stay mounted while its note moves between projects.
    setProjects((all) =>
      all.map((p) =>
        p.current === doc.id
          ? {
              ...p,
              files: p.files.map((f) => (f.id === doc.id ? { ...f, text, tableWidths, codeFolds } : f)),
            }
          : p,
      ),
    )
  }
  async function save(owner, file, text = file.text) {
    if (saving.current.has(file.id)) throw Error('文件正在保存，请稍后重试')
    saving.current.add(file.id)
    try {
      const raw = (file.bom ? '\ufeff' : '') + (file.eol ? text.replaceAll('\n', file.eol) : text)
      const version = await desktop.edit(owner.nativeId, file.path, {
        kind: 'save',
        version: file.version,
        text: raw,
      })
      patch(owner.id, (p) => ({
        ...p,
        files: p.files.map((f) => (f.id === file.id ? { ...f, savedText: text, version } : f)),
      }))
    } finally {
      saving.current.delete(file.id)
    }
  }
  function attachImages(batch) {
    patch(project.id, (p) => {
      const images = new Map(p.images)
      for (const { path, file } of batch) images.set(path, file)
      const folders = [...new Set([...p.folders, ...parents(project.storage.folder)])]
      return { ...p, images, folders }
    })
    return batch.map(({ name }) => imageLink(doc.folder, name, project.storage.folder))
  }
  async function saveStorage(input, keys) {
    const storage = validateStorage(input)
    if (project.saveStorage) {
      try {
        await project.saveStorage(storage, keys)
      } catch {
        throw Error('保存失败，请检查访问密钥及系统钥匙串权限。')
      }
    } else {
      try {
        localStorage.setItem('paper-isle.images.' + project.preferenceKey, JSON.stringify(storage))
      } catch {}
    }
    patch(project.id, (p) => ({ ...p, storage }))
  }
  function finishUpload(local, url, file, inEditor) {
    patch(project.id, (p) => {
      const images = new Map(p.images)
      images.set(url, file)
      const files = inEditor
        ? p.files
        : p.files.map((f) => {
            if (f.id !== doc.id) return f
            const edit = uploadEdit(f.text, local, url)
            if (!edit) return f
            return { ...f, text: f.text.slice(0, edit.from) + url + f.text.slice(edit.to) }
          })
      return { ...p, images, files }
    })
  }
  function addProject(spec) {
    const name = availableName(projects, spec.name)
    // Concurrent snapshots of identically named trees have independent preferences.
    const keys = new Set(projects.map((p) => p.preferenceKey))
    let preferenceKey = spec.preferenceKey
    for (let n = 2; keys.has(preferenceKey); n++) preferenceKey = spec.preferenceKey + ':' + n
    const added = makeProject({ ...spec, name, preferenceKey })
    if (spec.nativeId)
      setClosed((items) => items.filter((item) => item.owner.preferenceKey !== spec.preferenceKey))
    setProjects((all) => [...all, added])
    setActive(added.id)
  }
  // Preserve the in-page snapshot, including edits that have never existed on disk.
  function closeProject(owner) {
    const index = projects.indexOf(owner)
    const wasActive = owner.id === active
    const next = projects[index + 1] || projects[index - 1]
    // Desktop reopens from disk, so closing also releases the native directory handle and buffers.
    const snapshot = owner.nativeId
      ? { name: owner.name, preferenceKey: owner.preferenceKey, nativeId: owner.nativeId }
      : owner
    setClosed((items) => [...items, { owner: snapshot, index, wasActive }])
    setProjects((all) => all.filter((p) => p.id !== owner.id))
    if (wasActive) {
      setActive(next?.id)
      if (next && !next.open) patch(next.id, (p) => ({ ...p, open: true }))
    }
  }
  function reopenProject(activate) {
    const { owner, index } = lastClosed
    const restored = namedProject(owner, availableName(projects, owner.name))
    setClosed((items) => items.slice(0, -1))
    setProjects((all) => [...all.slice(0, index), restored, ...all.slice(index)])
    if (activate) setActive(restored.id)
    return restored
  }
  async function createEntry(owner, kind, folder, title) {
    // The project may contain other formats, but a new note is always Markdown.
    if (kind === 'new') {
      const type = fileType(title)
      if (type && type !== 'markdown') return '只能新建 Markdown 笔记，请去掉 ' + extension(title) + ' 后缀。'
      if (!stem(title).trim()) return '请输入笔记名称'
    }
    const filename = kind === 'folder' ? title : stem(title) + '.md'
    const path = joinPath(folder, filename)
    if (hasPath(owner, path)) return '此目录下已有同名文件或文件夹'
    if (kind === 'folder') {
      if (owner.nativeId) await desktop.edit(owner.nativeId, path, { kind: 'folder' })
      patch(owner.id, (p) => ({ ...p, open: true, folders: [...p.folders, path], expanded: expand(p, path) }))
    } else {
      const text = '# ' + stem(filename) + '\n\n'
      const file = documentFile(owner.name, folder, filename, text)
      if (owner.nativeId) {
        file.version = await desktop.edit(owner.nativeId, path, { kind: 'create', text })
        file.savedText = text
      }
      patch(owner.id, (p) => ({ ...p, files: [...p.files, file] }))
      visit(owner.id, file.id)
    }
  }
  async function rename(owner, folder, name) {
    if (!folder) {
      if (projects.some((p) => p.name === name && p.id !== owner.id)) return '已有同名项目'
      patch(owner.id, (p) => namedProject(p, name))
      return
    }
    const next = joinPath(parentOf(folder), name)
    if (next === folder) return
    if (hasPath(owner, next)) return '此目录下已有同名文件或文件夹'
    if (owner.nativeId) await desktop.edit(owner.nativeId, folder, { kind: 'renameFolder', to: next })
    // Match whole path segments so that siblings like "照片" and "照片集" stay independent.
    const move = (path) =>
      path === folder || path.startsWith(folder + '/') ? next + path.slice(folder.length) : path
    patch(owner.id, (p) => ({
      ...p,
      images: new Map(
        [...p.images].map(([path, file]) => [
          move(path),
          p.nativeId && typeof file === 'string' && file.startsWith('isleimg:')
            ? desktop.imageURL(p.nativeId, move(path))
            : file,
        ]),
      ),
      folders: p.folders.map(move),
      expanded: p.expanded.map(move),
      folderIcons: new Map([...p.folderIcons].map(([path, icon]) => [move(path), icon])),
      files: p.files.map((file) => {
        const path = move(file.path)
        return path === file.path ? file : { ...file, folder: parentOf(path), path }
      }),
    }))
  }
  async function renameNote(owner, note, title) {
    const filename = withExtension(title, extension(note.filename))
    if (!stem(filename).trim()) return '请输入文件名'
    if (filename === note.filename) return
    const path = joinPath(note.folder, filename)
    if (hasPath(owner, path)) return '此目录下已有同名文件或文件夹'
    if (owner.nativeId)
      await desktop.edit(owner.nativeId, note.path, {
        kind: 'move',
        version: note.version,
        destination: owner.nativeId,
        to: path,
      })
    patch(owner.id, (p) => ({
      ...p,
      files: p.files.map((f) => (f.id === note.id ? { ...f, filename, path } : f)),
    }))
  }

  async function moveNote(owner, note, destination, folder) {
    if (owner.id === destination.id && note.folder === folder) return
    const path = joinPath(folder, note.filename)
    if (hasPath(destination, path)) return '目标目录已有同名文件或文件夹，请选择其他目录。'
    if (owner.nativeId)
      await desktop.edit(owner.nativeId, note.path, {
        kind: 'move',
        version: note.version,
        destination: destination.nativeId,
        to: path,
      })
    if (owner.id !== destination.id) {
      owner.agentChats?.get(note.id)?.stop()
      owner.agentChats?.delete(note.id)
    }
    const moved = { ...note, project: destination.name, folder, path }
    const editing = doc?.id === note.id
    setProjects((all) =>
      all.map((p) => {
        if (p.id === destination.id) {
          const files =
            owner.id === p.id ? p.files.map((f) => (f.id === note.id ? moved : f)) : [...p.files, moved]
          const next = { ...p, files, open: true, expanded: expand(p, folder) }
          return editing ? openNote(next, note.id) : next
        }
        return p.id === owner.id ? withoutNote(p, note.id) : p
      }),
    )
    if (editing) setActive(destination.id)
  }

  async function deleteNote(owner, note) {
    const receipt =
      owner.nativeId &&
      (await desktop.edit(owner.nativeId, note.path, { kind: 'trash', version: note.version }))
    owner.agentChats?.get(note.id)?.stop()
    owner.agentChats?.delete(note.id)
    patch(owner.id, (p) => withoutNote(p, note.id))
    return receipt
  }

  async function restoreNote({ ownerId, note, position, wasOpen, receipt }) {
    const owner = projects.find((p) => p.id === ownerId)
    const folder = owner.folders.includes(note.folder) ? note.folder : ''
    let filename = note.filename
    const ext = extension(filename)
    for (let n = 2; hasPath(owner, joinPath(folder, filename)); n++) {
      filename = note.filename.slice(0, -ext.length) + ' (' + n + ')' + ext
    }
    const restored = { ...note, project: owner.name, folder, filename, path: joinPath(folder, filename) }
    if (owner.nativeId) await desktop.edit(owner.nativeId, restored.path, { kind: 'restore', receipt })
    patch(owner.id, (p) => {
      const files = [...p.files]
      files.splice(position, 0, restored)
      const next = { ...p, files, open: true, expanded: expand(p, folder) }
      return wasOpen ? openNote(next, note.id) : next
    })
    if (wasOpen) setActive(owner.id)
    return restored
  }

  function setIcon(owner, folder, icon) {
    patch(owner.id, (p) => {
      if (!folder) return { ...p, icon }
      const folderIcons = new Map(p.folderIcons)
      if (icon) folderIcons.set(folder, icon)
      else folderIcons.delete(folder)
      return { ...p, folderIcons }
    })
  }
  return {
    projects,
    refreshProject,
    loadDiskCopy,
    project,
    doc,
    visit,
    update,
    save,
    toggleProject,
    toggleFolder,
    addProject,
    attachImages,
    saveStorage,
    finishUpload,
    closeProject,
    lastClosed,
    reopenProject,
    createEntry,
    rename,
    renameNote,
    moveNote,
    deleteNote,
    restoreNote,
    setIcon,
  }
}
