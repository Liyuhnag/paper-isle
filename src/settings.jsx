import { desktop } from './desktop'
import { useState, useRef } from 'react'
import { SettingsDirectory, useSettingsNavigation } from './settings-directory'
import {
  ArrowLeft,
  ArrowRight,
  Check,
  ChevronDown,
  Download,
  Palette,
  Moon,
  PanelLeft,
  RotateCcw,
  Sun,
  Trash2,
  Upload,
} from 'lucide-react'
import { Menu } from './controls'
import { importTheme } from './themes'
import { ShortcutSettings } from './shortcut-settings'
import { PhoneSettings } from './phone-settings'
import { AgentSettings } from './agent-options'
import { ImageSettings } from './image-settings'
import { PaletteEditor } from './palette-editor'

export const layouts = [
  { code: 'A', name: '三栏工作台', detail: '同时查看项目、正文和 Agent' },
  { code: 'B', name: '专注写作', detail: '收起两侧面板，居中显示正文' },
  { code: 'C', name: '大纲视图', detail: '在正文右侧查看文档大纲' },
]

function Picker({ label, value, options, onChange, children, disabled }) {
  const [open, setOpen] = useState(false)
  const close = () => setOpen(false)
  return (
    <div className="type-picker">
      <button
        className="type-trigger"
        disabled={disabled}
        title={value.name}
        aria-label={label + '，' + value.name}
        aria-haspopup="menu"
        aria-expanded={open}
        onPointerDown={(e) => {
          if (open) e.stopPropagation()
        }}
        onClick={() => setOpen(!open)}
      >
        <span style={{ fontFamily: value.family }}>{value.name}</span>
        <ChevronDown size={15} />
      </button>
      {open && (
        <Menu className="type-menu" label={label} close={close}>
          {options.map((item) => (
            <button
              key={item.name}
              role="menuitemradio"
              aria-checked={item === value}
              onClick={() => {
                onChange(item.name)
                close()
              }}
            >
              <span title={item.name} style={{ fontFamily: item.family }}>
                {item.name}
              </span>
              {item === value && <Check size={16} />}
            </button>
          ))}
          {children && (
            <div onClick={close}>
              <div className="menu-rule" />
              {children}
            </div>
          )}
        </Menu>
      )}
    </div>
  )
}

function FontControls({ typography }) {
  const { library, font, selectFont, importFont, removeFont } = typography
  const upload = useRef(null)
  return (
    <>
      <div className="preference-line" id="settings-font" tabIndex={-1}>
        <span>正文字体</span>
        <div className="font-actions">
          <input
            type="file"
            hidden
            ref={upload}
            aria-label="选择字体文件"
            accept=".ttf,.otf,.woff,.woff2"
            onChange={(event) => {
              const [file] = event.target.files
              event.target.value = ''
              if (file) importFont(file)
            }}
          />
          <button
            className="import-type"
            aria-label="导入本地字体"
            title="导入本地字体（TTF、OTF、WOFF、WOFF2）"
            disabled={library.busy}
            onClick={() => upload.current.click()}
          >
            <Upload size={14} />
            {library.busy ? '载入中' : '导入'}
          </button>
          <Picker
            label="正文字体"
            value={font}
            options={library.fonts}
            onChange={selectFont}
            disabled={library.busy}
          >
            {removeFont && (
              <button
                role="menuitem"
                className="remove-theme"
                title="从编辑器移除，保留磁盘上的原文件"
                onClick={removeFont}
              >
                <Trash2 size={16} />
                移除此字体
              </button>
            )}
          </Picker>
        </div>
      </div>
      {library.error ? (
        <p role="alert" className="theme-error">
          {library.error}
        </p>
      ) : (
        font.temporary && (
          <p role="status" className="theme-status">
            本机存储不可用，这个字体只在本次打开时有效。
          </p>
        )
      )}
    </>
  )
}

function TypographyControls({ typography, openPalette }) {
  const { theme, themes, add, remove, change } = typography
  const upload = useRef(null)
  const [notice, setNotice] = useState(null)
  async function loadFile(event) {
    const [file] = event.target.files
    if (!file) return
    event.target.value = ''
    try {
      add(await importTheme(file))
      setNotice(
        /\.css$/i.test(file.name) ? { message: '已读取 CSS 中支持的排版和配色，界面样式不会导入。' } : null,
      )
    } catch (err) {
      setNotice({ error: true, message: err.message })
    }
  }
  function saveTheme() {
    const link = document.createElement('a')
    link.download = theme.name + '.json'
    const blob = new Blob([JSON.stringify(theme, null, 2)], { type: 'application/json' })
    if (desktop)
      return desktop
        .exportFile(link.download, blob)
        .catch(() => setNotice({ error: true, message: '导出主题失败' }))
    link.href = URL.createObjectURL(blob)
    link.click()
    setTimeout(() => URL.revokeObjectURL(link.href), 1000)
  }
  return (
    <>
      <div className="preference-line" id="settings-theme" tabIndex={-1}>
        <span>排版主题</span>
        <div className="theme-actions">
          <input
            type="file"
            hidden
            ref={upload}
            aria-label="选择主题文件"
            accept=".json,.css"
            onChange={loadFile}
          />
          <button
            className="import-type"
            aria-label="导入主题"
            title="导入排版主题或 CSS 样式"
            onClick={() => upload.current.click()}
          >
            <Upload size={14} />
            导入
          </button>
          <Picker
            label="排版主题"
            value={theme}
            options={themes}
            onChange={(theme) => {
              setNotice(null)
              change({ theme })
            }}
          >
            {typography.projectPalette === theme ? (
              <button role="menuitem" onClick={openPalette}>
                <Palette size={16} />
                调整项目配色
              </button>
            ) : (
              <button role="menuitem" onClick={saveTheme}>
                <Download size={16} />
                导出当前主题
              </button>
            )}
            {remove && (
              <button
                role="menuitem"
                className="remove-theme"
                onClick={() => {
                  setNotice(null)
                  remove()
                }}
              >
                <Trash2 size={16} />
                移除此主题
              </button>
            )}
          </Picker>
        </div>
      </div>
      {notice && (
        <p className={notice.error ? 'theme-error' : 'theme-status'} role={notice.error ? 'alert' : 'status'}>
          {notice.message}
        </p>
      )}
      <button className="preference-line palette-entry" aria-label="打开配色生成器" onClick={openPalette}>
        <span>配色生成器</span>
        <span className="palette-entry-icon" aria-hidden="true">
          <i />
          <i />
          <i />
          <i />
          <ArrowRight size={16} />
        </span>
      </button>
      <FontControls typography={typography} />
    </>
  )
}

export function SettingsPage({
  agents,
  project,
  saveStorage,
  typography,
  shortcuts,
  shortcutGroup,
  section,
  layout,
  setLayout,
  dark,
  setDark,
  scale,
  setScale,
  onBack,
  hasDocument,
  previewDocument,
  onPaletteApplied,
  onCompare,
}) {
  const navigation = useSettingsNavigation(section, shortcutGroup)
  const localDefault = !project || (project.storage.mode === 'local' && project.storage.folder === 'images')
  const [storageVersion, setStorageVersion] = useState(0)
  const [resetError, setResetError] = useState('')
  async function reset() {
    setResetError('')
    if (!localDefault) {
      try {
        await saveStorage({ mode: 'local', folder: 'images' })
      } catch (e) {
        setResetError(e.message)
        return
      }
    }
    setStorageVersion((v) => v + 1)
    if (desktop) agents.reset()
    shortcuts.reset()
    typography.reset()
    setDark(false)
    setScale(1)
    setLayout('A')
  }
  return (
    <>
      <SettingsDirectory navigation={navigation} prefs={shortcuts.prefs} />
      <PaletteEditor
        key={typography.theme.name}
        typography={typography}
        navigation={navigation}
        dark={dark}
        document={previewDocument}
        onApplied={onPaletteApplied}
        scale={scale}
      />
      <main
        className={'writing settings-page' + (navigation.paletteOpen ? ' hidden' : '')}
        {...typography.appearance}
        aria-labelledby="settings-preferences"
        inert={navigation.drawer}
      >
        <header className="topline doc-top">
          <button
            className="ico directory-toggle"
            ref={navigation.paletteOpen ? null : navigation.opener}
            title="打开设置目录"
            aria-label="打开设置目录"
            aria-controls="settings-directory"
            aria-expanded={navigation.drawer}
            onClick={() => navigation.setDrawer(true)}
          >
            <PanelLeft />
          </button>
          <button className="settings-back" onClick={onBack} title="返回 (Esc)">
            <ArrowLeft size={16} />
            {hasDocument ? '返回文稿' : '返回'}
          </button>
          <div className="fill" />
          {resetError && (
            <span className="storage-error" role="alert">
              {resetError}
            </span>
          )}
          <button
            className="settings-reset"
            onClick={reset}
            disabled={
              localDefault &&
              typography.isDefault &&
              shortcuts.isDefault &&
              (!desktop || agents.isDefault) &&
              !dark &&
              scale === 1 &&
              layout === 'A'
            }
          >
            <RotateCcw size={14} />
            恢复默认
          </button>
        </header>
        <div className="settings-scroll" onScroll={navigation.trackScroll}>
          <article>
            <h1 id="settings-preferences" tabIndex={-1}>
              设置
            </h1>
            <section aria-labelledby="settings-appearance">
              <h2 id="settings-appearance" tabIndex={-1}>
                外观
              </h2>
              <div className="preference-line" id="settings-mode" tabIndex={-1}>
                <span>明暗模式</span>
                <div className="segments" role="group" aria-label="主题">
                  <button aria-pressed={!dark} onClick={() => setDark(false)}>
                    <Sun size={15} />
                    浅色
                  </button>
                  <button aria-pressed={dark} onClick={() => setDark(true)}>
                    <Moon size={15} />
                    深色
                  </button>
                </div>
              </div>
              <TypographyControls typography={typography} openPalette={() => navigation.jump('palette')} />
              <div className="preference-line" id="settings-size" tabIndex={-1}>
                <span>文字大小</span>
                <div className="segments" role="group" aria-label="文字大小">
                  {[0.9, 1, 1.1, 1.2].map((n) => (
                    <button key={n} aria-pressed={scale === n} onClick={() => setScale(n)}>
                      {Math.round(n * 100)}%
                    </button>
                  ))}
                </div>
              </div>
              <div className="type-preview" role="region" aria-label="排版预览">
                <div className="heading level1 document-title">
                  <span className="heading-ink">山野徒步手记</span>
                </div>
                <div className="heading level2">
                  <span className="heading-ink">环湖路线</span>
                </div>
                <p>
                  <strong className="StrongEmphasis">六月的第一场雨</strong>
                  刚停，<em className="Emphasis">湖面还浮着一层薄雾</em>。我们{' '}
                  <del className="Strikethrough">07:30</del> 08:00 出发，沿着{' '}
                  <code className="InlineCode">lake.gpx</code> 行进。
                </p>
                <blockquote className="quote quote-start quote-end" aria-label="正文预览">
                  把周末交给山野，去听风穿过松林的声音。
                </blockquote>
              </div>
            </section>
            <ShortcutSettings
              shortcuts={shortcuts}
              expanded={navigation.expanded}
              onExpand={(kind) => (kind ? navigation.jump(kind) : navigation.setExpanded(''))}
            />
            {desktop && <AgentSettings prefs={agents} />}
            {desktop && <PhoneSettings document={previewDocument} />}
            <ImageSettings key={storageVersion} project={project} save={saveStorage} />
            <section aria-labelledby="settings-layout">
              <div className="layout-heading">
                <h2 id="settings-layout" tabIndex={-1}>
                  工作区布局
                </h2>
                <button className="compare-link" onClick={onCompare}>
                  对比布局
                  <ArrowRight size={14} />
                </button>
              </div>
              {layouts.map(({ code, name, detail }) => (
                <button
                  className="layout-line"
                  key={code}
                  aria-pressed={code === layout}
                  onClick={() => setLayout(code)}
                >
                  <span className={'diagram diagram-' + code} aria-hidden="true">
                    <i />
                  </span>
                  <span className="layout-description">
                    <strong>{name}</strong>
                    <span>{detail}</span>
                  </span>
                  {layout === code && <Check size={18} />}
                </button>
              ))}
            </section>
            <p className="settings-footnote">
              {typography.temporary ? '当前环境无法保存偏好，排版设置仅本次有效。' : '主题和字体保存在本机。'}
              返回文稿时应用布局。
            </p>
          </article>
        </div>
      </main>
    </>
  )
}
