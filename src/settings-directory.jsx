import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import {
  CaseSensitive,
  Bot,
  Images,
  Code2,
  Languages,
  Palette,
  Blend,
  PanelsTopLeft,
  Search,
  Sparkles,
  Smartphone,
  SunMoon,
  Type,
  X,
} from 'lucide-react'
import { desktop } from './desktop'
import { Logo } from './art'
import { matchesCommand } from './shortcuts'
import { commandList } from './commands'

const groups = [
  {
    title: '外观与排版',
    items: [
      { id: 'mode', title: '明暗模式', icon: SunMoon, aliases: '浅色 深色 夜间 暗色 背景 dark light' },
      {
        id: 'theme',
        title: '排版主题',
        icon: Palette,
        aliases: '导入主题 导出主题 主题样式 css theme',
      },
      {
        id: 'palette',
        title: '配色生成器',
        icon: Blend,
        aliases: '颜色 调色板 主色 预设 标题 引用 palette color',
      },
      { id: 'font', title: '正文字体', icon: Type, aliases: '导入字体 本地字体 霞鹜文楷 字体导入 font' },
      { id: 'size', title: '文字大小', icon: CaseSensitive, aliases: '字号 缩放 字体大小 size' },
    ],
  },
  {
    title: '快捷命令',
    items: [
      {
        id: 'markdown',
        title: 'Markdown 简写',
        icon: Code2,
        aliases: 'md 语法 快捷方式 触发符 快捷键 简写直接应用',
      },
      {
        id: 'ai',
        title: 'AI 提示词',
        icon: Sparkles,
        aliases: '助手 智能体 prompt 简写 快捷方式 触发符 快捷键' + (desktop ? '' : ' agent'),
      },
      { id: 'pinyin', title: '拼音检索', icon: Languages, aliases: '搜索 首字母 拼音搜索' },
    ],
  },
  {
    title: '工作区',
    items: [
      ...(desktop
        ? [
            {
              id: 'agents',
              title: 'Agent 接入',
              icon: Bot,
              aliases: 'Codex Claude Code 模型 权限 思考强度 本地助手 智能体',
            },
            {
              id: 'phone',
              title: '连接 iPhone',
              icon: Smartphone,
              aliases: '手机 配对 扫码 连接码 二维码 iOS Cloudflare',
            },
          ]
        : []),
      {
        id: 'images',
        title: '图片存储',
        icon: Images,
        aliases:
          '图片 附件 粘贴 目录 图床 本地 上传 对象存储 阿里云 腾讯云 七牛云 OSS COS S3 R2 Kodo MinIO cloudflare images storage',
      },
      {
        id: 'layout',
        title: '工作区布局',
        icon: PanelsTopLeft,
        aliases: '侧栏 面板 大纲视图 专注写作 三栏工作台 对比布局 layout',
      },
    ],
  },
]
const entries = groups.flatMap((group) => group.items).filter((item) => item.id !== 'palette')
const isCommand = (id) => id === 'markdown' || id === 'ai'

function matchesEntry(item, group, query, prefs) {
  if (matchesCommand(item, query, true) || matchesCommand(group, query, true)) return true
  if (!isCommand(item.id)) return false
  const term = query.startsWith(prefs[item.id]) ? query.slice(1) : query
  return commandList(item.id, prefs).some((command) => matchesCommand(command, term, prefs.pinyin))
}

// Render expanded command lists before measuring their position. Keep a clicked
// destination selected when several of the last entries share the same scroll limit.
export function useSettingsNavigation(section, shortcutGroup) {
  const initial = shortcutGroup || (section === 'preferences' ? 'mode' : section)
  const [active, setActive] = useState(initial)
  const [expanded, setExpanded] = useState(shortcutGroup || '')
  const [destination, setDestination] = useState({ id: shortcutGroup || section })
  const paletteOpen = destination.id === 'palette'
  const [drawer, setDrawer] = useState(false)
  const lastJump = useRef(null)
  const opener = useRef(null)
  function jump(id) {
    if (isCommand(id)) setExpanded(id)
    setActive(id)
    setDestination({ id })
    setDrawer(false)
  }
  useLayoutEffect(() => {
    const target = document.getElementById('settings-' + destination.id)
    if (paletteOpen) {
      target.focus({ preventScroll: true })
      return
    }
    const pane = target.closest('.settings-scroll')
    const heading = target.closest('section')?.querySelector('h2')
    // Preserve the section title and neighboring controls where they fit.
    const anchor =
      heading && target.offsetTop - heading.offsetTop + 110 < pane.clientHeight ? heading : target
    target.focus({ preventScroll: true })
    if (
      destination.id === 'preferences' ||
      (heading?.id === 'settings-appearance' && target.offsetTop + 100 < pane.clientHeight)
    ) {
      pane.scrollTop = 0
    } else anchor.scrollIntoView({ block: 'start' })
    lastJump.current = pane.scrollTop
  }, [destination])
  function trackScroll(event) {
    if (paletteOpen) return
    const pane = event.currentTarget
    if (pane.scrollTop === lastJump.current) return
    lastJump.current = null
    const limit = pane.getBoundingClientRect().top + Math.min(135, pane.clientHeight * 0.23)
    const current = entries.findLast(
      ({ id }) => document.getElementById('settings-' + id).getBoundingClientRect().top <= limit,
    )
    const atEnd = pane.scrollHeight - pane.clientHeight - pane.scrollTop < 1
    setActive(atEnd ? 'layout' : current?.id || 'mode')
  }
  function closeDrawer() {
    setDrawer(false)
    requestAnimationFrame(() => opener.current?.focus())
  }
  return {
    active,
    expanded,
    setExpanded,
    jump,
    trackScroll,
    drawer,
    setDrawer,
    closeDrawer,
    opener,
    paletteOpen,
  }
}

export function SettingsDirectory({ navigation, prefs }) {
  const { active, drawer, setDrawer, closeDrawer } = navigation
  const [query, setQuery] = useState('')
  const search = useRef(null)
  const close = useRef(null)
  const term = query.trim().toLowerCase().replace(/\s/g, '')
  const results = groups
    .map((group) => ({
      ...group,
      items: group.items.filter((item) => matchesEntry(item, group, term, prefs)),
    }))
    .filter((group) => group.items.length)

  useEffect(() => {
    const narrow = matchMedia(navigation.paletteOpen ? '(max-width: 949px)' : '(max-width: 649px)')
    function resize() {
      setDrawer(false)
    }
    function handleKey(event) {
      if (event.defaultPrevented || event.isComposing) return
      if ((event.metaKey || event.ctrlKey) && event.key === 'k') {
        event.preventDefault()
        setDrawer(narrow.matches)
        requestAnimationFrame(() => search.current?.select())
      }
    }
    window.addEventListener('keydown', handleKey)
    narrow.addEventListener('change', resize)
    return () => {
      window.removeEventListener('keydown', handleKey)
      narrow.removeEventListener('change', resize)
    }
  }, [setDrawer, navigation.paletteOpen])
  useLayoutEffect(() => {
    if (drawer) close.current.focus()
  }, [drawer])
  function jump(id) {
    setQuery('')
    navigation.jump(id)
  }
  function handleKey(event) {
    if (event.nativeEvent.isComposing) return
    if (event.key === 'Escape' && (query || drawer)) {
      event.preventDefault()
      if (query) setQuery('')
      else closeDrawer()
    } else if (event.key === 'Enter' && event.target === search.current && results.length) {
      event.preventDefault()
      jump(results[0].items[0].id)
    }
  }
  return (
    <>
      {drawer && <div className="settings-shade" onClick={closeDrawer} />}
      <aside
        id="settings-directory"
        aria-label="设置目录"
        className={
          'settings-directory' + (navigation.paletteOpen ? ' palette-nav' : '') + (drawer ? ' open' : '')
        }
        onKeyDown={handleKey}
      >
        <header className="topline">
          <Logo />
          设置目录
          <div className="fill" />
          <button
            ref={close}
            className="ico directory-toggle"
            aria-label="关闭设置目录"
            onClick={closeDrawer}
          >
            <X />
          </button>
        </header>
        <div className="finder settings-find">
          <Search size={15} />
          <input
            ref={search}
            placeholder="搜索设置"
            aria-label="搜索设置"
            aria-keyshortcuts="Meta+K Control+K"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
          {query ? (
            <button
              aria-label="清空搜索"
              onClick={() => {
                setQuery('')
                search.current.focus()
              }}
            >
              <X size={14} />
            </button>
          ) : (
            <kbd>⌘ K</kbd>
          )}
        </div>
        <nav aria-label="设置项">
          {results.map(({ title, items }) => (
            <section key={title}>
              <h2>{title}</h2>
              {items.map(({ id, title, icon: Icon }) => (
                <button
                  key={id}
                  aria-current={active === id ? 'location' : undefined}
                  onClick={() => jump(id)}
                >
                  <Icon size={16} />
                  {title}
                  {isCommand(id) && <kbd aria-hidden="true">{prefs[id]}</kbd>}
                </button>
              ))}
            </section>
          ))}
          {!results.length && (
            <p className="no-results" role="status">
              没有匹配的设置
            </p>
          )}
        </nav>
      </aside>
    </>
  )
}
