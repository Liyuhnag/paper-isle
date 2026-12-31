// The desktop build talks only to the app's own Tauri commands. The HTML preview
// has no filesystem access and keeps its existing in-memory project adapter.
import { Channel, invoke } from '@tauri-apps/api/core'
import { fileType, stem } from './formats'

function base64(bytes) {
  let binary = ''
  for (let offset = 0; offset < bytes.length; offset += 32768)
    binary += String.fromCharCode(...bytes.subarray(offset, offset + 32768))
  return btoa(binary)
}

export function dirty(file) {
  return !!file?.conflict || (file?.savedText !== undefined && file.text !== file.savedText)
}

function imageURL(id, path) {
  return 'isleimg://localhost/' + id + '/' + path.split('/').map(encodeURIComponent).join('/')
}

async function openProject(recent, onChange) {
  const changes = new Channel(onChange)
  const snapshot = await invoke('open_project', { recent, changes })
  if (!snapshot) return null
  return projectSnapshot(snapshot)
}

function projectSnapshot(snapshot) {
  const { id, images, notes } = snapshot
  const readme = ({ path }) => fileType(path) === 'markdown' && stem(path).toLowerCase() === 'readme'
  notes.sort(
    (a, b) =>
      Number(readme(b)) - Number(readme(a)) || a.path.localeCompare(b.path, 'zh-CN', { numeric: true }),
  )
  const expanded = notes[0]?.path.split('/').slice(0, -1) || []
  return {
    ...snapshot,
    nativeId: id,
    images: new Map(
      images.map((path) => {
        const version = snapshot.imageVersions?.[path]
        return [path, imageURL(id, path) + (version ? '?v=' + encodeURIComponent(version) : '')]
      }),
    ),
    notes: notes.map(({ path, raw, version }) => ({
      version,
      path,
      folder: path.slice(0, Math.max(0, path.lastIndexOf('/'))),
      filename: path.split('/').at(-1),
      text: raw.replace(/^\ufeff/, '').replace(/\r\n?/g, '\n'),
      bom: raw.startsWith('\ufeff'),
      eol: raw.match(/\r\n?|\n/)?.[0],
    })),
    expanded: expanded.map((_, index) => expanded.slice(0, index + 1).join('/')),
    saveStorage: (config, keys) => invoke('save_storage', { id, config, keys }),
    testStorage: (config, keys) => invoke('test_storage', { id, config, keys }),
    writeImage: (name, bytes, folder) => invoke('write_image', { id, name, folder, bytes: base64(bytes) }),
  }
}

export const desktop =
  typeof __DESKTOP__ !== 'undefined' && __DESKTOP__
    ? {
        openProject,
        phone: (request) => invoke('phone', { request }),
        copyText: (text) => invoke('copy_content', { content: { text } }),
        copyPng: async (blob) =>
          invoke('copy_content', { content: { png: base64(new Uint8Array(await blob.arrayBuffer())) } }),
        paste: async (images) => {
          const value = await invoke('paste_content', { images })
          if (value.png)
            return new File([Uint8Array.from(atob(value.png), (c) => c.charCodeAt(0))], 'clipboard.png', {
              type: 'image/png',
            })
          return value.text
        },
        agents: () => invoke('local_agents'),
        agentModels: (provider) => invoke('agent_models', { provider }),
        answerAgent: (job, approval, allow) => invoke('answer_agent', { job, approval, allow }),
        refresh: async (id, versions) => projectSnapshot(await invoke('refresh_project', { id, versions })),
        chooseAgent: (provider, reset = false) => invoke('choose_agent', { provider, reset }),
        runAgent: (request, receive) => {
          const stream = new Channel()
          stream.onmessage = receive
          return invoke('run_agent', { request, stream })
        },
        stopAgent: (job) => invoke('stop_agent', { job }),
        imageURL,
        recent: () => invoke('recent_projects'),
        close: (id) => invoke('close_project', { id }),
        edit: (id, path, op) => invoke('edit_project', { id, path, op }),
        exportFile: async (name, blob) =>
          invoke('export_file', { name, bytes: base64(new Uint8Array(await blob.arrayBuffer())) }),
        external: (url) => invoke('open_external', { url }),
        revealImage: (id, path) => invoke('reveal_image', { id, path }),
        dirty: (dirty) => invoke('set_dirty', { dirty }),
      }
    : null
