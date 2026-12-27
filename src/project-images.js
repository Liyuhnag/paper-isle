export const imageExtension = /\.(?:avif|bmp|gif|jpe?g|png|svg|webp)$/i
export const isLocalImage = (file) =>
  imageExtension.test(file.name) || /^image\/(?:avif|bmp|gif|jpeg|png|svg\+xml|webp)$/i.test(file.type)

export const imageFolder = 'images'

export function imageType(name) {
  const ext = name.match(imageExtension)?.[0].slice(1).toLowerCase()
  if (!ext) return ''
  return 'image/' + ({ svg: 'svg+xml', jpg: 'jpeg' }[ext] || ext)
}

export function imageLink(folder, name, directory = imageFolder) {
  const parts = folder ? folder.split('/') : []
  const target = directory.split('/')
  let common = 0
  while (common < parts.length && parts[common] === target[common]) common++
  const prefix =
    '../'.repeat(parts.length - common) +
    target
      .slice(common)
      .map((p) => p.replaceAll(' ', '%20') + '/')
      .join('')
  const escaped = name.replace(/[\s%#?()<>:&]/g, (ch) =>
    encodeURIComponent(ch).replace('(', '%28').replace(')', '%29'),
  )
  return prefix + escaped
}

function filename(file, clipboard) {
  const ext =
    file.name.match(imageExtension)?.[0] ||
    '.' +
      ({
        'image/svg+xml': 'svg',
        'image/jpeg': 'jpg',
      }[file.type] ||
        file.type.split('/')[1] ||
        'png')
  let base = file.name
    .replace(imageExtension, '')
    .normalize('NFC')
    // oxlint-disable-next-line no-control-regex -- Strip ASCII controls from filenames.
    .replace(/[\\/:*?"<>|\u0000-\u001f]/g, '-')
    .trim()
    .replace(/^\.+|[. ]+$/g, '')
  if (clipboard || !base) {
    const stamp = new Date().toISOString().replace(/[-:.]/g, '').replace('T', '-').slice(0, 15)
    const id = crypto.getRandomValues(new Uint32Array(1))[0].toString(16).padStart(8, '0')
    base = 'image-' + stamp + '-' + id
  }
  return [Array.from(base).slice(0, 60).join(''), ext]
}

// Pick the final project-relative names before inserting text, so a slow disk
// cannot move the paste point or change what the import dialog previews.
export function prepareImages(images, files, clipboard, storage) {
  const directory = storage?.folder || imageFolder
  const occupied = new Set([...images.keys()].map((path) => path.normalize('NFC').toLowerCase()))
  return files.map((file) => {
    const [base, ext] = filename(file, clipboard || storage?.mode === 'cloud')
    let name = base + ext
    for (let n = 2; occupied.has(directory + '/' + name.toLowerCase()); n++) name = base + '-' + n + ext
    const path = directory + '/' + name
    occupied.add(path.toLowerCase())
    return { name, path, file }
  })
}
