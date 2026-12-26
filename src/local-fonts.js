import { useEffect, useRef, useState } from 'react'

// Keep binaries out of preferences and exported themes. IndexedDB returns Blob
// handles so unselected fonts don't have to be decoded when a document opens.
async function fontStore(mode, request) {
  const db = await new Promise((resolve, reject) => {
    const open = indexedDB.open('paper-isle.fonts', 1)
    open.onupgradeneeded = () => open.result.createObjectStore('fonts', { keyPath: 'name' })
    open.onsuccess = () => resolve(open.result)
    open.onerror = () => reject(open.error)
  })
  try {
    return await new Promise((resolve, reject) => {
      const tx = db.transaction('fonts', mode)
      const result = request(tx.objectStore('fonts'))
      tx.oncomplete = () => resolve(result.result)
      tx.onabort = () => reject(tx.error)
    })
  } finally {
    db.close()
  }
}

let nextId = 0
function localFace({ name, blob }) {
  const url = URL.createObjectURL(blob)
  // Never interpolate a user-controlled filename into a CSS family or URL.
  const id = 'paper-isle-local-' + ++nextId
  const face = new FontFace(id, 'url("' + url + '")')
  return {
    name,
    face,
    family: '"' + id + '", "LXGW WenKai", var(--sans)',
    dispose() {
      document.fonts.delete(face)
      URL.revokeObjectURL(url)
    },
  }
}

export function useLocalFonts(builtins) {
  const [local, setLocal] = useState([])
  const registered = useRef(new Set())
  const [busy, setBusy] = useState(true)
  const [error, setError] = useState('')
  const fonts = [...builtins, ...local]

  useEffect(() => {
    let cancelled = false
    const faces = registered.current
    fontStore('readonly', (store) => store.getAll())
      .then((records) => {
        if (!cancelled) setLocal(records.map(localFace))
      })
      .catch(() => {
        /* A sandboxed viewer can still use fonts for this session. */
      })
      .finally(() => {
        if (!cancelled) setBusy(false)
      })
    return () => {
      cancelled = true
      for (const font of faces) font.dispose()
      faces.clear()
    }
  }, [])

  useEffect(() => {
    for (const font of local) {
      if (registered.current.has(font)) continue
      document.fonts.add(font.face)
      registered.current.add(font)
    }
  }, [local])

  async function add(file, select) {
    setError('')
    if (!/\.(ttf|otf|woff2?)$/i.test(file.name)) {
      setError('请选择 TTF、OTF、WOFF 或 WOFF2 字体文件。')
      return
    }
    setBusy(true)
    const base = file.name.replace(/\.[^.]+$/, '').trim() || '本地字体'
    let name = base
    for (let i = 2; fonts.some((font) => font.name === name); i++) name = base + ' (' + i + ')'
    let font
    try {
      const record = { name, blob: new Blob([await file.arrayBuffer()], { type: file.type }) }
      font = localFace(record)
      await font.face.load()
      try {
        await fontStore('readwrite', (store) => store.add(record))
      } catch {
        font.temporary = true
      }
      setLocal((prev) => [...prev, font])
      select(name)
    } catch {
      font?.dispose()
      setError('无法读取这个字体，请检查文件是否完整或换一个字体文件。')
    } finally {
      setBusy(false)
    }
  }

  async function remove(font, select) {
    setBusy(true)
    setError('')
    try {
      if (!font.temporary) await fontStore('readwrite', (store) => store.delete(font.name))
      setLocal((prev) => prev.filter((item) => item !== font))
      select(builtins[0].name)
      registered.current.delete(font)
      font.dispose()
    } catch {
      setError('未能移除字体，请重试。')
    } finally {
      setBusy(false)
    }
  }

  return { fonts, busy, error, add, remove, clearError: () => setError('') }
}
