import { desktop } from './desktop'
import { useLayoutEffect, useRef, useState } from 'react'
import {
  ArrowUpRight,
  Check,
  Copy,
  Download,
  FileText,
  Globe,
  ImagePlus,
  Link2,
  Minus,
  Pencil,
  Plus,
  RotateCcw,
  X,
} from 'lucide-react'
import { Dialog } from './controls'
import { insertPictures, pictureSource } from './pictures'
import { resolveLink } from './targets'
import { isLocalImage, imageLink, prepareImages } from './project-images'

function useObjectURL(file) {
  const [url, setUrl] = useState('')
  useLayoutEffect(() => {
    if (!file || typeof file === 'string') return setUrl(file || '')
    const src = URL.createObjectURL(file)
    setUrl(src)
    return () => URL.revokeObjectURL(src)
  }, [file])
  return url
}

const captionOf = (file) => {
  const name = file.name.replace(/\.[^.]+$/, '')
  return /^(?:image|pasted image|clipboard|blob)$/i.test(name) ? '' : name
}
function imageFiles(data) {
  const files = Array.from(data?.files || []).filter(isLocalImage)
  if (files.length) return files
  return Array.from(data?.items || [])
    .filter((item) => item.kind === 'file')
    .map((item) => item.getAsFile())
    .filter((file) => file && isLocalImage(file))
}
export function PictureDialog({ view, range, doc, images, storage, projectHasCloud, close, attachImages }) {
  const picker = useRef(null)
  const [entry, setEntry] = useState(null)
  const file = entry?.file
  const [path, setPath] = useState('')
  const [caption, setCaption] = useState(
    range.replaceImage ? range.caption : range.manual ? view.state.sliceDoc(range.from, range.to) : '',
  )
  const [error, setError] = useState('')
  const source = file || pictureSource({ images, folder: doc.folder, cover: doc.cover }, path.trim())
  const src = useObjectURL(source)
  function select(image, pasted = false) {
    if (!image) return
    if (!isLocalImage(image)) return setError('请选择本地图片。')
    setError('')
    const [selected] = prepareImages(images, [image], pasted, storage)
    setEntry(selected)
    setPath(imageLink(doc.folder, selected.name, storage.folder))
    if (!caption || (file && caption === captionOf(file))) setCaption(captionOf(image))
  }
  function submit(event) {
    event.preventDefault()
    if (!path.trim()) return
    if (range.snapshot && (range.snapshot !== view.state.doc || !view.dom.isConnected))
      return setError('原文已变化，请重新选择图片位置。')
    const href = entry ? attachImages([entry])[0] : path.trim()
    close()
    insertPictures(view, range, [{ path: href, caption }])
  }
  return (
    <Dialog
      title={range.replaceImage ? '替换图片' : '插入图片'}
      icon={ImagePlus}
      kind="picture"
      close={close}
    >
      <form
        onSubmit={submit}
        onPaste={(e) => {
          const [image] = imageFiles(e.clipboardData)
          if (image) {
            e.preventDefault()
            select(image, true)
          }
        }}
      >
        <input
          type="file"
          hidden
          ref={picker}
          accept="image/*"
          aria-label="选择图片文件"
          onChange={(e) => select(e.target.files[0])}
        />
        <button
          type="button"
          className="pick-image"
          data-autofocus
          onClick={() => picker.current.click()}
          onDragOver={(e) => e.preventDefault()}
          onDrop={(e) => {
            e.preventDefault()
            select(e.dataTransfer.files[0])
          }}
        >
          {src ? (
            <img src={src} alt="待插入图片" onError={() => setError('这张图片无法显示，请重新选择。')} />
          ) : (
            <ImagePlus size={24} />
          )}
          <span>{src ? '更换图片' : '选择、粘贴或拖入图片'}</span>
        </button>
        <label htmlFor="picture-path">图片路径</label>
        <div className="field">
          <input
            id="picture-path"
            value={path}
            placeholder={'例如 ' + imageLink(doc.folder, '湖边.jpg', storage.folder)}
            onChange={(e) => {
              setEntry(null)
              setError('')
              setPath(e.target.value)
            }}
          />
        </div>
        <label htmlFor="picture-caption">图片说明</label>
        <div className="field">
          <input
            id="picture-caption"
            value={caption}
            placeholder="可选，显示在图片下方"
            onChange={(e) => setCaption(e.target.value)}
          />
        </div>
        <small className="project-note" role={error ? 'alert' : undefined}>
          {error ||
            (file
              ? storage.mode === 'cloud' && projectHasCloud
                ? '上传后使用访问地址，并保留项目内副本。'
                : '图片将放入项目的 ' + storage.folder + '/ 目录。'
              : path && !source
                ? '当前项目中未找到图片，仍可插入标记。'
                : '可直接填写相对路径，图片只在本机读取。')}
        </small>
        <div className="dialog-actions">
          <button type="button" onClick={close}>
            取消
          </button>
          <button type="submit" disabled={!path.trim() || !!error}>
            {range.replaceImage ? '替换' : '插入'}
          </button>
        </div>
      </form>
    </Dialog>
  )
}

export function ProjectPicture({ file, filename, close }) {
  const src = useObjectURL(file)
  return src ? <Viewer picture={{ src, filename, caption: filename, alt: filename }} close={close} /> : null
}

function Viewer({ picture, close }) {
  const modal = useRef(null)
  const drag = useRef(null)
  const [zoom, setZoom] = useState(1)
  const [saveError, setSaveError] = useState(false)
  async function saveOriginal(e) {
    if (!desktop) return
    e.preventDefault()
    setSaveError(false)
    try {
      const response = await fetch(picture.src)
      if (!response.ok) throw Error()
      await desktop.exportFile(picture.filename, await response.blob())
    } catch {
      setSaveError(true)
    }
  }
  const [pan, setPan] = useState({ x: 0, y: 0 })
  const change = (value) => {
    const scale = Math.min(6, Math.max(0.25, value))
    setZoom(scale)
    if (scale <= 1) setPan({ x: 0, y: 0 })
  }
  useLayoutEffect(() => {
    const dialog = modal.current
    dialog.showModal()
    return () => dialog.close()
  }, [])
  return (
    <dialog
      ref={modal}
      aria-label="查看图片"
      className="image-viewer"
      onCancel={(e) => {
        e.preventDefault()
        close()
      }}
      onKeyDown={(e) => {
        e.stopPropagation()
        if (['+', '=', '-', '0', 'Escape'].includes(e.key)) e.preventDefault()
        if (e.key === 'Escape') close()
        else if (e.key === '0') change(1)
        else if (e.key === '+' || e.key === '=') change(zoom * 1.25)
        else if (e.key === '-') change(zoom / 1.25)
      }}
    >
      <div
        className="image-stage"
        onWheel={(e) => change(zoom * (e.deltaY < 0 ? 1.12 : 1 / 1.12))}
        onDoubleClick={(e) => {
          if (e.target.tagName === 'IMG') change(zoom === 1 ? 2 : 1)
        }}
        onClick={(e) => {
          if (e.target === e.currentTarget) close()
        }}
      >
        <img
          src={picture.src}
          alt={picture.alt}
          draggable={false}
          style={{
            transform: 'translate(' + pan.x + 'px,' + pan.y + 'px) scale(' + zoom + ')',
            cursor: zoom > 1 ? 'grab' : 'zoom-in',
          }}
          onPointerDown={(e) => {
            if (zoom <= 1) return
            e.currentTarget.setPointerCapture(e.pointerId)
            drag.current = { x: e.clientX - pan.x, y: e.clientY - pan.y }
          }}
          onPointerMove={(e) => {
            if (!drag.current) return
            const bounds = e.currentTarget.getBoundingClientRect()
            const limit = (value, size) => Math.max(-size / 2, Math.min(size / 2, value))
            setPan({
              x: limit(e.clientX - drag.current.x, bounds.width),
              y: limit(e.clientY - drag.current.y, bounds.height),
            })
          }}
          onLostPointerCapture={() => (drag.current = null)}
        />
      </div>
      <button className="close-image" aria-label="关闭图片" title="关闭 (Esc)" onClick={close}>
        <X />
      </button>
      <div className="zoom-controls">
        <button title="缩小" aria-label="缩小" disabled={zoom <= 0.25} onClick={() => change(zoom / 1.25)}>
          <Minus size={17} />
        </button>
        <output>{Math.round(zoom * 100)}%</output>
        <button title="放大" aria-label="放大" disabled={zoom >= 6} onClick={() => change(zoom * 1.25)}>
          <Plus size={17} />
        </button>
        <button title="适应窗口" aria-label="适应窗口" onClick={() => change(1)}>
          <RotateCcw size={16} />
        </button>
        <a
          onClick={saveOriginal}
          href={picture.src}
          download={picture.filename}
          aria-label="保存原图"
          title="保存原图"
        >
          <Download size={16} />
        </a>
      </div>
      {(saveError || picture.caption) && (
        <div className="viewer-caption">{saveError ? '保存图片失败' : picture.caption}</div>
      )}
    </dialog>
  )
}

function LinkPreview({ link, follow, edit, hold, hide }) {
  const ref = useRef(null)
  const [copied, setCopied] = useState(false)
  const Icon = link.error ? Link2 : link.external ? Globe : FileText
  useLayoutEffect(() => {
    const popup = ref.current
    const root = popup.offsetParent
    const anchor = link.element.getBoundingClientRect()
    const bounds = root.getBoundingClientRect()
    const scale = bounds.width / root.offsetWidth
    const x = (anchor.left - bounds.left) / scale
    const bottom = (anchor.bottom - bounds.top) / scale + 7
    const top = (anchor.top - bounds.top) / scale - 7 - popup.offsetHeight
    popup.style.left = Math.max(8, Math.min(x, root.clientWidth - popup.offsetWidth - 8)) + 'px'
    popup.style.top = Math.max(6, bottom + popup.offsetHeight > root.clientHeight - 8 ? top : bottom) + 'px'
    setCopied(false)
  }, [link])
  async function copy() {
    try {
      await navigator.clipboard.writeText(link.element.dataset.href)
      setCopied(true)
    } catch {
      const range = document.createRange()
      range.selectNodeContents(ref.current.querySelector('.link-address'))
      getSelection().removeAllRanges()
      getSelection().addRange(range)
    }
  }
  return (
    <div
      ref={ref}
      role="group"
      aria-label="链接预览"
      className="link-preview"
      onMouseEnter={hold}
      onMouseLeave={hide}
      onFocus={hold}
      onMouseDown={(e) => e.preventDefault()}
    >
      <div className="link-preview-row">
        <Icon size={16} />
        <button disabled={link.error} onClick={() => follow(link)}>
          <span>{link.title}</span>
          {!link.error && <ArrowUpRight size={14} />}
        </button>
        <button title="复制链接" aria-label="复制链接" onClick={copy}>
          {copied ? <Check size={15} /> : <Copy size={15} />}
        </button>
        {!link.element.closest('.md-table') && (
          <button title="编辑链接" aria-label="编辑链接" onClick={() => edit(link.element)}>
            <Pencil size={14} />
          </button>
        )}
      </div>
      {link.excerpt && <p>{link.excerpt}</p>}
      <div className="link-address">{link.href}</div>
    </div>
  )
}

export function followLink(item, notify, onNavigate) {
  if (item.error) return notify(item.title)
  if (item.external) {
    if (desktop) desktop.external(item.href).catch(() => notify('无法打开链接'))
    else window.open(item.href, '_blank', 'noopener,noreferrer')
  } else onNavigate(item.target, item.offset)
}

export function useDocumentActions({
  project,
  doc,
  viewRef,
  onNavigate,
  notify,
  attachImages,
  source,
  type,
}) {
  const [picture, setPicture] = useState(null)
  const [link, setLink] = useState(null)
  const timer = useRef(null)
  const hold = () => clearTimeout(timer.current)
  const clear = () => {
    hold()
    setLink(null)
  }
  const hide = () => {
    hold()
    timer.current = setTimeout(clear, 170)
  }
  const live = !source && type === 'markdown'
  useLayoutEffect(() => {
    const dismiss = (e) => {
      if (e.key === 'Escape' && link) {
        e.preventDefault()
        clear()
      } else if (e.key !== 'Tab' && e.key !== 'Enter') clear()
    }
    window.addEventListener('keydown', dismiss, true)
    window.addEventListener('resize', clear)
    return () => {
      hold()
      window.removeEventListener('keydown', dismiss, true)
      window.removeEventListener('resize', clear)
    }
  }, [link])
  useLayoutEffect(() => {
    clear()
    setPicture(null)
  }, [doc.id, doc.text, live])
  function follow(item) {
    clear()
    followLink(item, notify, onNavigate)
  }
  function edit(element) {
    const view = viewRef.current
    const pos = view.posAtDOM(element)
    clear()
    view.dispatch({ selection: { anchor: pos }, scrollIntoView: true })
    view.focus()
  }
  function activate(event) {
    const el = event.target.closest('[data-href],.picture-zoom')
    if (!el || !live) return
    event.preventDefault()
    event.stopPropagation()
    if (el.matches('.picture-zoom')) {
      const img = el.querySelector('img')
      setPicture({
        src: img.src,
        alt: img.alt,
        filename: img.dataset.filename,
        caption: el.parentElement.querySelector('.picture-caption')?.textContent || img.alt,
      })
    } else if (event.altKey && !el.closest('.md-table')) edit(el)
    else follow(resolveLink(el, project, doc))
  }
  function intercept(event) {
    if (live && event.target.closest('[data-href],.picture-zoom')) {
      event.preventDefault()
      event.stopPropagation()
      return true
    }
  }
  function show(event) {
    const el = event.target.closest('[data-href]')
    if (!el || !live) return
    hold()
    if (link?.element === el) return
    timer.current = setTimeout(() => {
      if (el.isConnected) setLink({ element: el, ...resolveLink(el, project, doc) })
    }, 240)
  }
  function receive(event, transfer, drop) {
    if (type !== 'markdown' || event.target.closest('.md-table,input,textarea,select')) return
    const files = imageFiles(transfer)
    if (!files.length) return
    event.preventDefault()
    event.stopPropagation()
    const view = viewRef.current
    const pos = drop ? view.posAtCoords({ x: event.clientX, y: event.clientY }) : null
    addImages(files, pos == null ? view.state.selection.main : { from: pos, to: pos }, !drop)
  }
  function addImages(files, range, pasted = true) {
    const paths = attachImages(prepareImages(project.images, files, pasted, project.storage))
    insertPictures(
      viewRef.current,
      range,
      files.map((file, i) => ({ path: paths[i], caption: captionOf(file) })),
    )
  }
  return {
    intercept,
    clear,
    setPicture,
    addImages,
    follow,
    events: {
      onClickCapture: activate,
      onMouseOver: show,
      onMouseOut: (e) => {
        if (e.target.closest('[data-href]')) hide()
      },
      onFocusCapture: show,
      onBlurCapture: (e) => {
        if (e.target.closest('[data-href]')) hide()
      },
      onScrollCapture: clear,
      onKeyDownCapture: (e) => {
        if (e.key === 'Enter' && e.target.closest('[data-href]')) activate(e)
      },
      onDragOverCapture: (e) => {
        if (type === 'markdown' && e.dataTransfer.types.includes('Files')) e.preventDefault()
      },
      onDropCapture: (e) => receive(e, e.dataTransfer, true),
      onPasteCapture: (e) => receive(e, e.clipboardData, false),
    },
    overlay: (
      <>
        {picture?.file ? (
          <ProjectPicture {...picture} close={() => setPicture(null)} />
        ) : (
          picture && <Viewer picture={picture} close={() => setPicture(null)} />
        )}
        {link && <LinkPreview link={link} follow={follow} edit={edit} hold={hold} hide={hide} />}
      </>
    ),
  }
}
