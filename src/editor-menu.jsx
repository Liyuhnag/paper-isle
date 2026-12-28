import { useState } from 'react'
import { createPortal } from 'react-dom'
import {
  AlignLeft,
  ArrowDown,
  ArrowUp,
  Bold,
  Braces,
  Clipboard,
  Code2,
  Copy,
  CopyPlus,
  FileText,
  FolderOpen,
  Heading,
  Image,
  ImagePlus,
  Italic,
  Languages,
  Link2,
  Maximize,
  Pencil,
  PenLine,
  Plus,
  Scissors,
  Search,
  Sparkles,
  Strikethrough,
  Text,
  TextQuote,
  Trash2,
  Unlink,
  WandSparkles,
  WrapText,
  ChevronDown,
  ChevronRight,
  CheckCheck,
  RemoveFormatting,
  ExternalLink,
  BookOpen,
  Scaling,
} from 'lucide-react'
import { Dialog } from './controls'
import { EditorPopup } from './editor-popup'
import { markdownCommands, applyCommand } from './commands'
import { codeFolds, fenceAt, languageFor, LanguageOptions, setCodeLanguage, toggleCode } from './code-block'
import { desktop } from './desktop'
import { linkAttributes, projectPath, resolveLink } from './targets'
import { pictureWidth, pictureSource, media } from './pictures'
import {
  chapterFold,
  deleteBlock,
  formatRange,
  moveBlock,
  markdownRange,
  neighbor,
  plainText,
  quoteText,
  replaceRange,
} from './editor-operations'

const polish = [
  ['智能润色', undefined],
  ['精简表达', '精简所选文字，删除重复内容，保留原意和关键细节。'],
  ['扩写', '扩写所选文字，把观点和依据讲清楚，不要虚构事实。'],
  ['专业化', '将所选文字改写为严谨、准确的专业表述。'],
  ['口语化', '用简洁、自然的口语改写所选文字。'],
  ['自定义要求', ''],
]
const item = (label, icon, run, extra) => ({ label, icon, run, ...extra })
const group = (label, icon, items) => ({ label, icon, items })

function LinkDialog({ view, range, link, close }) {
  const [text, setText] = useState(link?.label ?? view.state.sliceDoc(range.from, range.to))
  const [href, setHref] = useState(link?.href ?? '')
  const [error, setError] = useState('')
  function submit(e) {
    e.preventDefault()
    const address = href.trim()
    if (!address || /[\r\n]/.test(address) || /^(?!https?:|mailto:)[a-z][a-z\d+.-]*:/i.test(address))
      return setError('请输入项目内路径、章节地址、网址或邮箱链接。')
    const label = (text.trim() || address)
      .replace(/[\r\n]+/g, ' ')
      .replace(/\\([[\]])/g, '$1')
      .replace(/[[\]]/g, '\\$&')
    const url = address.replace(/[ <>()]/g, (ch) => '%' + ch.charCodeAt(0).toString(16))
    const title = link?.title ? ' "' + link.title.replace(/["\\]/g, '\\$&') + '"' : ''
    const insert = '[' + label + '](' + url + title + ')'
    close()
    replaceRange(view, range, insert)
  }
  return createPortal(
    <Dialog title={link ? '编辑链接' : '添加链接'} icon={Link2} kind="editor-link" close={close}>
      <form
        onSubmit={submit}
        onKeyDown={(e) => {
          if (e.key === 'Escape' && !e.nativeEvent.isComposing) {
            e.preventDefault()
            e.stopPropagation()
            close()
          }
        }}
      >
        <label htmlFor="link-label">显示文字</label>
        <div className="field">
          <input id="link-label" value={text} onChange={(e) => setText(e.target.value)} />
        </div>
        <label htmlFor="link-href">链接地址</label>
        <div className="field">
          <input
            id="link-href"
            data-autofocus
            value={href}
            placeholder="https:// 或项目内相对路径"
            onChange={(e) => setHref(e.target.value)}
          />
        </div>
        {error && <small role="alert">{error}</small>}
        <div className="dialog-actions">
          <button type="button" onClick={close}>
            取消
          </button>
          <button type="submit" disabled={!href.trim()}>
            {link ? '保存' : '插入链接'}
          </button>
        </div>
      </form>
    </Dialog>,
    view.dom.closest('.workspace'),
  )
}

async function png(src) {
  let blob = src
  if (typeof src === 'string') {
    const response = await fetch(src)
    if (!response.ok) throw Error()
    blob = await response.blob()
  }
  if (blob.type === 'image/png') return blob
  const url = URL.createObjectURL(blob)
  try {
    const img = document.createElement('img')
    img.src = url
    await img.decode()
    const canvas = document.createElement('canvas')
    canvas.width = img.naturalWidth
    canvas.height = img.naturalHeight
    canvas.getContext('2d').drawImage(img, 0, 0)
    return await new Promise((resolve, reject) =>
      canvas.toBlob((file) => (file ? resolve(file) : reject(Error())), 'image/png'),
    )
  } finally {
    URL.revokeObjectURL(url)
  }
}

export function EditorMenu({
  anchor,
  view,
  doc,
  project,
  type,
  source,
  actions,
  ask,
  search,
  picture,
  notify,
  close,
  open,
}) {
  const { point, range, snapshot, block, heading, section, snippet, link, stage } = anchor
  const selected = range.from !== range.to
  const md = type === 'markdown'
  const raw = (where) => snapshot.sliceString(where.from, where.to)
  const valid = () => view.dom.isConnected && view.state.doc === snapshot
  const target = selected ? range : block
  const later = (stage, extra) => open({ ...anchor, stage, ...extra })
  const prompt = (action, where = target, text) =>
    ask(
      action,
      {
        ...where,
        point: Math.max(where.from, Math.min(point, where.to)),
        paragraph: !selected && where === block && block.from !== block.to,
      },
      text,
    )
  const askAgent = item('询问 Agent', Sparkles, () => prompt('ask'), { tone: 'ask-agent', shortcut: '⌘ J' })
  const polishMenu = group(
    '润色文字',
    WandSparkles,
    polish.map(([title, text]) => item(title, PenLine, () => prompt('polish', target, text))),
  )
  const translate = group(
    '翻译',
    Languages,
    ['简体中文', '英语', '日语', '韩语', '法语', '其他语言…'].map((lang) =>
      item(lang, Languages, () =>
        prompt(
          'polish',
          target,
          lang === '其他语言…'
            ? '请将所选文字翻译为'
            : '请将所选文字翻译为' + lang + '，保留段落结构和格式。',
        ),
      ),
    ),
  )
  async function copy(text) {
    try {
      if (desktop) await desktop.copyText(text)
      else await navigator.clipboard.writeText(text)
      notify('已复制')
      return true
    } catch {
      notify('无法访问剪贴板，请用 ⌘ C 复制')
      return false
    }
  }
  async function paste() {
    try {
      const text = desktop ? await desktop.paste(md && !snippet) : await navigator.clipboard.readText()
      if (!valid()) return notify('原文已变化，请重新粘贴')
      if (text instanceof File) return actions.addImages([text], range)
      if (text) return replaceRange(view, range, text.replace(/\r\n?/g, '\n'))
      notify('剪贴板没有文字，粘贴图片请用 ⌘ V')
    } catch {
      notify('请按 ⌘ V 粘贴')
    }
  }
  const pasteItem = item('粘贴', Clipboard, paste, { shortcut: '⌘ V' })
  const copySelection = [
    item(
      '剪切',
      Scissors,
      async () => {
        if ((await copy(raw(range))) && valid()) replaceRange(view, range, '')
      },
      { shortcut: '⌘ X' },
    ),
    item('复制', Copy, () => copy(raw(range)), { shortcut: '⌘ C' }),
    pasteItem,
    group('复制为', CopyPlus, [
      item('复制为纯文本', Text, () => copy(md && !snippet ? plainText(raw(range)) : raw(range))),
      ...(md ? [item('复制为 Markdown', Code2, () => copy(raw(markdownRange(view.state, range))))] : []),
      item('复制精确引用', TextQuote, () => copy(quoteText(doc, snapshot, range, section))),
    ]),
  ]
  const addLink = item('添加链接', Link2, () => later('link', { editing: null }))
  const chapterLink = item('复制章节链接', Link2, () => {
    const name = section.label.replace(/[\\[\]]/g, '\\$&')
    copy(
      '[' +
        name +
        '](' +
        encodeURIComponent(doc.filename).replace(/\(/g, '%28').replace(/\)/g, '%29') +
        '#' +
        encodeURIComponent(section.label).replace(/\(/g, '%28').replace(/\)/g, '%29') +
        ')',
    )
  })
  if (stage === 'link')
    return <LinkDialog view={view} range={anchor.editing || range} link={anchor.editing} close={close} />
  if (stage === 'language') {
    const { fence } = anchor
    const tag = fence.info ? raw(fence.info).split(/\s/, 1)[0] : ''
    return createPortal(
      <LanguageOptions
        anchor={anchor}
        current={languageFor(tag)}
        close={close}
        choose={(entry) => {
          close()
          if (valid()) setCodeLanguage(view, fence, entry)
        }}
      />,
      view.dom.closest('.workspace'),
    )
  }
  function paragraphMenu() {
    const above = neighbor(view.state, block, -1, type)
    const below = neighbor(view.state, block, 1, type)
    const gap = md && !/^\s*(?:[-+*]|\d+[.)])\s/.test(raw(block)) ? '\n\n' : '\n'
    return group('段落操作', AlignLeft, [
      item('上移段落', ArrowUp, () => moveBlock(view, block, above), { disabled: !above }),
      item('下移段落', ArrowDown, () => moveBlock(view, block, below), { disabled: !below }),
      item('复制一份', CopyPlus, () =>
        replaceRange(view, { from: block.to, to: block.to }, gap + raw(block), gap.length),
      ),
      null,
      item('删除段落', Trash2, () => deleteBlock(view, block), { tone: 'danger' }),
    ])
  }
  function markdownItem(cmd, where) {
    return item(cmd.title, cmd.icon, () => applyCommand(view, { ...where, manual: true, heading }, cmd))
  }
  function conversions() {
    const entries = markdownCommands.filter((cmd) => cmd.prefix !== undefined)
    const plain = entries.filter((cmd) => cmd.prefix === '')
    const headings = entries.filter((cmd) => cmd.prefix.startsWith('#'))
    const lists = entries.filter((cmd) => cmd.prefix && !cmd.prefix.startsWith('#'))
    return group('转换为', WrapText, [
      ...[...plain, ...headings].map((cmd) => markdownItem(cmd, target)),
      null,
      ...lists.map((cmd) => markdownItem(cmd, target)),
      markdownItem(
        markdownCommands.find((cmd) => cmd.title === '代码块'),
        target,
      ),
    ])
  }
  function insert() {
    return group('插入', Plus, [
      item('图片', ImagePlus, () => picture({ ...range, snapshot })),
      addLink,
      ...markdownCommands.filter((cmd) => cmd.multiline).map((cmd) => markdownItem(cmd, range)),
    ])
  }
  function format() {
    return group(
      '格式',
      Bold,
      [
        ['加粗', Bold, '**', '⌘ B'],
        ['斜体', Italic, '*', '⌘ I'],
        ['删除线', Strikethrough, '~~'],
        ['行内代码', Code2, '`'],
        ['清除格式', RemoveFormatting, ''],
      ].map(([label, icon, marker, shortcut]) =>
        item(label, icon, () => formatRange(view, range, marker), { shortcut }),
      ),
    )
  }
  function pictureItems() {
    const src = pictureSource(view.state.facet(media), link.href)
    const path = projectPath(doc.folder, link.href)
    const local = desktop && path && project.images.has(path)
    const size = pictureWidth(snapshot, link.to)
    return [
      item(
        '放大查看',
        Maximize,
        () => actions.setPicture(anchor.image ?? { file: src, filename: link.href.split('/').at(-1) }),
        { disabled: !src },
      ),
      item(
        '复制图片',
        Copy,
        async () => {
          try {
            if (desktop) await desktop.copyPng(await png(src))
            else await navigator.clipboard.write([new ClipboardItem({ 'image/png': png(src) })])
            notify('已复制图片')
          } catch {
            notify('无法复制图片，请放大后保存原图')
          }
        },
        { disabled: !src },
      ),
      item('复制图片路径', Link2, () => copy(link.href)),
      null,
      item('替换图片', ImagePlus, () =>
        picture({ from: link.from, to: link.to, caption: link.label, replaceImage: true, snapshot }),
      ),
      group(
        '调整宽度',
        Scaling,
        [25, 50, 75, 100, null].map((n) =>
          item(
            n ? n + '%' : '自动宽度',
            Scaling,
            () => {
              const text = n ? '<!--paper-isle:width=' + n + '%-->' : ''
              if (size.width !== n) replaceRange(view, { from: link.to, to: size.to }, text)
            },
            { selected: n === size.width },
          ),
        ),
      ),
      ...(desktop
        ? [
            item(
              '在 Finder 中显示',
              FolderOpen,
              () => desktop.revealImage(project.nativeId, path).catch((e) => notify(String(e))),
              { disabled: local ? false : '仅支持项目内的本地图片' },
            ),
          ]
        : []),
    ]
  }
  function linkItems() {
    const attrs = linkAttributes(link)
    const resolved = resolveLink(
      { dataset: { href: attrs['data-href'], linkTitle: link.title } },
      project,
      doc,
    )
    return [
      item('打开链接', ExternalLink, () => actions.follow(resolved), {
        disabled: resolved.error ? resolved.title : false,
      }),
      item('编辑链接', Pencil, () => later('link', { editing: link })),
      item('复制链接地址', Copy, () => copy(link.href)),
      item('取消链接', Unlink, () => replaceRange(view, link, link.label), {
        disabled: raw(link) === link.label && '此网址由编辑器自动识别',
      }),
    ]
  }
  function codeItems() {
    const fence = snippet.fence != null ? fenceAt(view.state, snippet.fence + 1) : null
    const folded = fence && view.state.field(codeFolds).has(snippet.fence)
    const code = selected ? range : snippet
    return [
      item('复制代码', Copy, () => copy(raw(code))),
      ...(fence
        ? [
            item('切换语言', Braces, () => later('language', { fence })),
            ...(!source
              ? [
                  item(folded ? '展开代码块' : '折叠代码块', folded ? ChevronRight : ChevronDown, () =>
                    toggleCode(view, fence, folded),
                  ),
                ]
              : []),
          ]
        : []),
      null,
      item('解释代码', BookOpen, () => prompt('ask', code, '解释这段代码的目的、关键步骤和边界情况。'), {
        tone: 'ask-agent',
      }),
      item('优化代码', WandSparkles, () =>
        prompt('polish', code, '优化这段代码，保持原有行为和缩进。不要返回额外的代码围栏。'),
      ),
      null,
      ...(selected ? copySelection : [pasteItem]),
    ]
  }
  function headingItems() {
    const fold = chapterFold(view, section)
    return [
      item(
        fold?.folded ? '展开章节' : '折叠章节',
        fold?.folded ? ChevronRight : ChevronDown,
        () => fold.toggle(),
        { disabled: !fold },
      ),
      chapterLink,
      item('复制整个章节', Copy, () => copy(raw(section))),
      item('总结本节', Sparkles, () => prompt('summary', section, '总结本节的主要内容与关键结论。'), {
        tone: 'ask-agent',
      }),
      null,
      conversions(),
      insert(),
      paragraphMenu(),
    ]
  }
  let title, icon, items
  if (!selected && link) {
    title = link.image ? '图片操作' : '链接操作'
    icon = link.image ? Image : Link2
    items = link.image ? pictureItems() : linkItems()
  } else if (snippet) {
    title = '代码块操作'
    icon = Code2
    items = codeItems()
  } else if (selected) {
    title = '所选文字'
    icon = TextQuote
    items = [
      askAgent,
      polishMenu,
      item('解释所选内容', BookOpen, () => prompt('ask', range, '请结合上下文解释所选内容。')),
      item('检查逻辑与事实', CheckCheck, () =>
        prompt('ask', range, '检查所选内容的逻辑与事实，分别列出理由、依据和需要进一步核实的内容。'),
      ),
      translate,
      null,
      ...copySelection,
      ...(md ? [null, format(), addLink] : []),
      null,
      item('在项目中搜索', Search, () => search(raw(range))),
    ]
  } else if (heading && section) {
    title = '章节操作'
    icon = Heading
    items = headingItems()
  } else {
    title = md ? '段落操作' : '源码操作'
    icon = md ? Text : FileText
    items = [
      askAgent,
      item('从这里续写', PenLine, () => prompt('continue', range)),
      null,
      pasteItem,
      item('复制当前段落', Copy, () => copy(raw(block)), { disabled: block.from === block.to }),
      ...(section ? [chapterLink] : []),
      ...(md ? [null, conversions(), insert()] : []),
      null,
      paragraphMenu(),
    ]
  }
  return <EditorPopup anchor={anchor} view={view} icon={icon} title={title} items={items} close={close} />
}
