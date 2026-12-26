// Reference host for a Node-based desktop shell. pickFolder is supplied by the
// native host. The UI never chooses an absolute path or gets a filesystem API.
import { randomUUID } from 'node:crypto'
import { readdir, readFile, mkdir, lstat, realpath, writeFile } from 'node:fs/promises'
import { basename, join } from 'node:path'
import { fileType } from '../src/formats.js'
import { createStorage } from './object-storage.mjs'
import { defaults } from '../src/image-preferences.js'
import { imageExtension } from '../src/project-images.js'

async function collect(root, entries, folder = '') {
  for (const item of await readdir(join(root, folder), { withFileTypes: true })) {
    const { name } = item
    if (name.startsWith('.') || name === 'node_modules' || item.isSymbolicLink()) continue
    const path = folder ? folder + '/' + name : name
    if (item.isDirectory()) await collect(root, entries, path)
    else if (item.isFile() && (fileType(name) || imageExtension.test(name))) {
      const bytes = await readFile(join(root, path))
      entries.push({ path, bytes: new Uint8Array(bytes) })
    }
  }
}

export function createProjectFiles(pickFolder, storage = createStorage()) {
  const roots = new Map()
  return {
    async openProject() {
      const selected = await pickFolder()
      if (!selected) return null
      const root = await realpath(selected)
      const entries = []
      await collect(root, entries)
      const id = randomUUID()
      roots.set(id, root)
      const config = await storage.open(root).catch(() => defaults)
      return { id, name: basename(root), entries, storage: config }
    },
    async testStorage(id, config, keys) {
      const root = roots.get(id)
      if (!root) throw Error('未打开项目')
      return storage.test(root, config, keys)
    },
    async saveStorage(id, config, keys) {
      const root = roots.get(id)
      if (!root) throw Error('未打开项目')
      return storage.save(root, config, keys)
    },
    async writeImage(id, name, bytes) {
      const root = roots.get(id)
      if (
        !root ||
        typeof name !== 'string' ||
        /^[.]/.test(name) ||
        /[\\/:\0]/.test(name) ||
        !imageExtension.test(name) ||
        !(bytes instanceof Uint8Array) ||
        !bytes.length
      )
        throw new Error('无效的图片或项目')
      const target = storage.snapshot(root)
      let folder = root
      for (const part of target.folder.split('/')) {
        folder = join(folder, part)
        try {
          await mkdir(folder)
        } catch (err) {
          if (err.code !== 'EEXIST') throw err
        }
        if (!(await lstat(folder)).isDirectory() || (await realpath(folder)) !== folder)
          throw new Error('图片目录必须在项目内')
      }
      // Create exclusively, including when another app adds a namesake after opening.
      await writeFile(join(folder, name), bytes, { flag: 'wx' })
      return target.upload(name, bytes)
    },
  }
}
