import { Facet } from '@codemirror/state'
import { WidgetType } from '@codemirror/view'
import { isolateHistory } from '@codemirror/commands'
import { projectPath } from './targets'
import lake from '../assets/alpine.webp'

export const media = Facet.define({ combine: (values) => values[0] })
export function pictureSource(config, href) {
  if (config.cover && href === '山谷.webp') return lake
  if (!/^https:\/\//i.test(href)) return config.images?.get(projectPath(config.folder, href))
  if (config.images?.has(href)) return config.images.get(href)
  // Our generated names survive project moves and changes to the upload profile.
  const name = href.split('/').at(-1)
  if (!/^image-\d{8}-\d{6}-[0-9a-f]{8}(?:-\d+)?\.\w+$/i.test(name)) return
  for (const [path, file] of config.images || []) {
    if (path.endsWith('/' + name)) return file
  }
  // Only the desktop host can opt into retrieving its configured image URLs.
  if (config.remoteBase && href.startsWith(config.remoteBase + '/')) return href
}

export function pictureWidth(doc, end) {
  const marker = /^<!--paper-isle:width=(25|50|75|100)%-->/.exec(doc.sliceString(end, end + 32))
  return { width: marker ? Number(marker[1]) : null, to: end + (marker?.[0].length || 0) }
}

export class Picture extends WidgetType {
  constructor(file, alt, href, title, block, width) {
    super()
    Object.assign(this, { file, alt, href, title, block, width })
  }
  eq(other) {
    return ['file', 'alt', 'href', 'title', 'block', 'width'].every((k) => this[k] === other[k])
  }
  toDOM(view) {
    const wrap = document.createElement('span')
    wrap.className = 'md-picture' + (this.block ? ' full-picture' : '')
    const caption = this.title || this.alt
    const edit = document.createElement('button')
    edit.type = 'button'
    edit.className = 'picture-edit'
    edit.title = '编辑图片标记'
    edit.setAttribute('aria-label', edit.title)
    edit.onmousedown = (e) => e.preventDefault()
    edit.onclick = (e) => {
      e.stopPropagation()
      const from = view.posAtDOM(wrap)
      view.dispatch({ selection: { anchor: from + 2 }, scrollIntoView: true })
      view.focus()
    }
    const unavailable = () => {
      wrap.classList.add('missing')
      edit.textContent =
        (this.file ? '图片无法显示' : /^https?:/i.test(this.href) ? '未加载网络图片' : '找不到图片') +
        ' · ' +
        (this.alt || this.href)
      edit.title = this.href + ' · 点击编辑'
      wrap.replaceChildren(edit)
      view.requestMeasure()
    }
    if (!this.file) {
      unavailable()
      return wrap
    }
    const zoom = document.createElement('button')
    zoom.type = 'button'
    zoom.className = 'picture-zoom'
    if (this.width) {
      if (this.block) zoom.style.width = this.width + '%'
      else {
        wrap.style.width = this.width + '%'
        zoom.style.width = '100%'
      }
      zoom.style.maxWidth = '100%'
    }
    zoom.title = '放大查看'
    zoom.setAttribute('aria-label', '放大查看图片' + (caption ? '，' + caption : ''))
    const image = new Image()
    image.alt = this.alt
    if (this.width) image.style.width = '100%'
    image.dataset.filename =
      projectPath(view.state.facet(media).folder, this.href)?.split('/').pop() || this.file.name
    image.referrerPolicy = 'no-referrer'
    image.draggable = false
    image.onload = () => view.requestMeasure()
    image.onerror = unavailable
    if (this.file === lake) image.className = 'journal-cover'
    else if (typeof this.file === 'string') image.dataset.filename = this.href.split('/').at(-1)
    else wrap.blobURL = URL.createObjectURL(this.file)
    image.src = wrap.blobURL || this.file
    zoom.append(image)
    wrap.append(zoom, edit)
    if (caption && this.block) {
      const label = document.createElement('span')
      label.className = 'picture-caption'
      label.textContent = caption
      wrap.append(label)
    }
    return wrap
  }
  destroy(wrap) {
    const img = wrap.querySelector('img')
    if (img) img.onload = img.onerror = null
    if (wrap.blobURL) URL.revokeObjectURL(wrap.blobURL)
  }
}

// Only insert portable Markdown. File storage belongs to the project.
export function insertPictures(view, range, items) {
  const { from, to } = range
  const doc = view.state.doc
  const before = !range.replaceImage && from > doc.lineAt(from).from ? '\n\n' : ''
  const after = range.replaceImage ? '' : to < doc.lineAt(to).to ? '\n\n' : '\n'
  const tags = items.map(({ path, caption }) => {
    const label = caption.replace(/[\r\n]+/g, ' ').replace(/[\\[\]]/g, '\\$&')
    const target = path
      .replace(/ /g, '%20')
      .replace(/\(/g, '%28')
      .replace(/\)/g, '%29')
      .replace(/</g, '%3C')
      .replace(/>/g, '%3E')
    return '![' + label + '](' + target + ')'
  })
  const insert = before + tags.join('\n\n') + after
  view.dispatch({
    changes: { from, to, insert },
    selection: {
      anchor:
        from + insert.length + (range.replaceImage && to < doc.length && doc.lineAt(to).to === to ? 1 : 0),
    },
    annotations: isolateHistory.of('full'),
    scrollIntoView: true,
    userEvent: 'input.image',
  })
  view.focus()
}
