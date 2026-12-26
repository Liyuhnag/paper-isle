import { Fragment, useState } from 'react'
import { createPortal } from 'react-dom'
import {
  ArrowLeft,
  Check,
  ChevronDown,
  ChevronRight,
  FolderOpen,
  Eye,
  LockKeyhole,
  Moon,
  PanelLeft,
  RefreshCw,
  RotateCcw,
  Search,
  SlidersHorizontal,
  Sun,
  X,
} from 'lucide-react'
import { Menu } from './controls'
import { DocumentSample } from './editor'
import { appearance, paletteTheme, variables } from './themes'
import { advanced, contrastChecks, core, data, engine, fields, math, newPalette } from './palette'
import sample from '../assets/配色预览.md'

const modeLabel = { light: '浅色', dark: '深色' }
const labels = ['主色', '辅助色', '背景', '正文']
const presets = data.presets.map((preset) => ({
  ...preset,
  swatches: core.map((id) => preset.values[engine.key(fields.get(id), preset.mode)]),
}))

function Swatches({ colors }) {
  return (
    <span className="palette-swatches" aria-hidden="true">
      {colors.map((color, i) => (
        <i key={i} style={{ backgroundColor: color }} />
      ))}
    </span>
  )
}

function Dropdown({ label, trigger, className = '', children }) {
  const [anchor, setAnchor] = useState(null)
  const close = () => setAnchor(null)
  return (
    <>
      <button
        className={className}
        aria-label={label}
        title={label}
        aria-haspopup="menu"
        aria-expanded={!!anchor}
        onClick={(e) => setAnchor(anchor ? null : { trigger: e.currentTarget })}
      >
        {trigger}
        <ChevronDown size={14} />
      </button>
      {anchor &&
        createPortal(
          <Menu label={label} className="palette-menu" close={close} anchor={anchor}>
            <div onClick={close}>{children}</div>
          </Menu>,
          anchor.trigger.closest('.workspace'),
        )}
    </>
  )
}

function ColorField({ field, entry, change, label, unlock }) {
  const { id, opacity } = field
  const [draft, setDraft] = useState(null)
  const [error, setError] = useState('')
  const color = entry.colors[id]
  const rgba = math.parse(color)
  const hex = math.hex(rgba)
  const alpha =
    opacity && rgba[3] < 1
      ? Math.round(rgba[3] * 255)
          .toString(16)
          .padStart(2, '0')
      : ''
  const locked = entry.locked.has(id)
  function type(value) {
    setDraft(value)
    try {
      change(id, value)
      setError('')
    } catch (e) {
      setError(e.message)
    }
  }
  function update(rgb, alpha) {
    setDraft(null)
    setError('')
    change(id, math.format([...rgb.slice(0, 3), alpha], opacity))
  }
  return (
    <div className={'palette-field' + (error ? ' invalid' : '')}>
      <span className="field-label" title={label}>
        {label}
      </span>
      <div className="color-value">
        <label className="color-chip" style={{ backgroundColor: color }}>
          <input
            type="color"
            aria-label={'选取' + label}
            value={hex}
            onChange={(e) => update(math.parse(e.target.value), rgba[3])}
          />
        </label>
        <input
          type="text"
          aria-label={label + '色值'}
          spellCheck={false}
          value={draft ?? (hex + alpha).toUpperCase()}
          onChange={(e) => type(e.target.value)}
          aria-invalid={!!error}
          title={error || color}
          onFocus={(e) => e.target.select()}
          onBlur={() => {
            setDraft(null)
            setError('')
          }}
          onKeyDown={(e) => {
            if (e.key === 'Enter' && !error) e.currentTarget.blur()
            if (e.key === 'Escape' && draft !== null) {
              e.preventDefault()
              e.currentTarget.blur()
            }
          }}
        />
      </div>
      {unlock && (
        <button
          className={'auto-color' + (locked ? ' locked' : '')}
          title={'重新自动计算' + label}
          aria-label={label + '恢复自动'}
          onClick={() => unlock(id)}
        >
          {locked ? (
            <>
              <LockKeyhole size={12} />
              锁定
            </>
          ) : (
            '自动'
          )}
        </button>
      )}
      {opacity && (
        <label className="opacity-level">
          <input
            type="range"
            aria-label={label + '透明度'}
            min="0"
            max="100"
            value={Math.round(rgba[3] * 100)}
            onChange={(e) => update(rgba, Number(e.target.value) / 100)}
          />
          <span>{Math.round(rgba[3] * 100)}%</span>
        </label>
      )}
      {error && <small role="alert">{error}</small>}
    </div>
  )
}

function AdvancedColors({ entry, change, unlock }) {
  const [query, setQuery] = useState('')
  const [expanded, setExpanded] = useState([])
  const term = query.trim().toLowerCase()
  const locks = advanced.flatMap((g) => g.items).filter((f) => entry.locked.has(f.id)).length
  const groups = advanced
    .map(({ label, items }) => ({
      label,
      items: items.filter((f) => [label, f.label, f.subgroup].join(' ').toLowerCase().includes(term)),
    }))
    .filter((group) => group.items.length)
  return (
    <div className="palette-advanced">
      <div className="palette-section-title">
        <h2>高级颜色</h2>
        {locks > 0 && <span>{locks} 项锁定</span>}
        <button onClick={() => unlock()}>
          <RotateCcw size={13} />
          全部恢复自动
        </button>
      </div>
      <p>手动修改会锁定该项，点击锁定图标恢复自动。</p>
      <label className="palette-filter">
        <Search size={14} />
        <input
          type="search"
          value={query}
          placeholder="搜索颜色名称"
          aria-label="搜索高级颜色"
          onChange={(e) => setQuery(e.target.value)}
        />
      </label>
      {groups.map(({ label, items }) => {
        const open = !!term || expanded.includes(label)
        return (
          <div className="palette-group" key={label}>
            <button
              aria-expanded={open}
              disabled={!!term}
              onClick={() => setExpanded(open ? expanded.filter((x) => x !== label) : [...expanded, label])}
            >
              {open ? <ChevronDown size={15} /> : <ChevronRight size={15} />}
              {label}
              <span>{items.length}</span>
            </button>
            {open &&
              items.map((field, index) => (
                <Fragment key={field.id}>
                  {field.subgroup && field.subgroup !== items[index - 1]?.subgroup && <b>{field.subgroup}</b>}
                  <ColorField
                    field={field}
                    label={field.label}
                    entry={entry}
                    change={change}
                    unlock={unlock}
                  />
                </Fragment>
              ))}
          </div>
        )
      })}
      {!groups.length && <div className="no-results">没有匹配的颜色</div>}
    </div>
  )
}

function headingOptions(theme) {
  return {
    align: theme.align === 'left' ? 'left' : 'center',
    h2Style: theme.h2Style === 'capsule' ? 'capsule' : 'twin',
  }
}

function PalettePreview({ state, typography, scale, headings, setHeadings, note }) {
  const hasNote = !!note?.text.trim()
  const [previewMode, setPreviewMode] = useState(hasNote ? 'note' : 'sample')
  const { mode } = state
  const theme = paletteTheme(state, '', headings)
  const style = variables(theme, typography.font, mode === 'dark')
  const centered = headings.align === 'center'
  const twin = headings.h2Style === 'twin'
  return (
    <div className="palette-preview">
      <div className="preview-bar">
        <span>实时预览</span>
        <div className="segments" role="group" aria-label="选择预览">
          {hasNote && (
            <button aria-pressed={previewMode === 'note'} onClick={() => setPreviewMode('note')}>
              当前文稿
            </button>
          )}
          <button aria-pressed={previewMode === 'sample'} onClick={() => setPreviewMode('sample')}>
            排版示例
          </button>
        </div>
      </div>
      <div className="heading-options" role="group" aria-label="标题样式">
        <button
          title="切换一级标题对齐方式"
          onClick={() => setHeadings({ ...headings, align: centered ? 'left' : 'center' })}
        >
          H1 · {centered ? '居中' : '左对齐'}
          <RefreshCw size={11} />
        </button>
        <button
          title="切换二级标题样式"
          onClick={() => setHeadings({ ...headings, h2Style: twin ? 'capsule' : 'twin' })}
        >
          H2 · {twin ? '双子塔' : '胶囊'}
          <RefreshCw size={11} />
        </button>
      </div>
      <div
        className="palette-sheet"
        {...appearance(theme, mode === 'dark')}
        style={{ ...style, '--scale': scale }}
      >
        <DocumentSample
          text={previewMode === 'note' ? note.text : sample}
          cover={previewMode === 'note' ? note.cover : true}
          folder={previewMode === 'note' ? note.folder : ''}
          images={previewMode === 'note' ? note.images : undefined}
        />
      </div>
    </div>
  )
}

export function PaletteEditor({ typography, navigation, dark, document: note, onApplied, scale }) {
  const { projectName, projectPalette, theme } = typography
  const base = projectPalette || theme
  const [draft, setState] = useState(null)
  const [headings, setHeadings] = useState(() => headingOptions(base))
  const [message, setMessage] = useState('')
  const [mobilePreview, setMobilePreview] = useState(false)
  if (!navigation.paletteOpen) return null
  const state = draft ?? newPalette(dark, base.generated)
  const { mode } = state
  const entry = state.modes[mode]
  const { colors } = entry
  const target = mode === 'light' ? 'dark' : 'light'
  const choices = presets.filter((item) => item.mode === mode)
  const preset = choices.find((item) => item.id === entry.preset)
  const leave = () => navigation.jump('theme')

  // The upstream engine edits in place. Only an explicit apply changes the project.
  function update(action, text = '') {
    const next = structuredClone(state)
    action(next)
    setState(next)
    setMessage(text)
  }
  function edit(id, value) {
    update((next) => engine.edit(next, mode, id, value))
  }
  function unlock(id) {
    update((next) => engine.unlock(next, mode, id))
  }
  function apply() {
    typography.applyPalette(state, headings)
    onApplied()
  }
  return (
    <main
      className={'writing settings-page palette-page' + (mobilePreview ? ' show-sample' : '')}
      aria-labelledby="settings-palette"
      inert={navigation.drawer}
      onKeyDown={(e) => {
        if (e.key === 'Escape' && !e.defaultPrevented && !e.nativeEvent.isComposing) {
          e.preventDefault()
          leave()
        }
      }}
    >
      <header className="topline doc-top">
        <button
          className="ico directory-toggle"
          ref={navigation.opener}
          title="打开设置目录"
          aria-label="打开设置目录"
          onClick={() => navigation.setDrawer(true)}
        >
          <PanelLeft />
        </button>
        <button className="settings-back" onClick={leave} title="返回设置 (Esc)">
          <ArrowLeft size={16} />
          设置
        </button>
        <div className="fill" />
        <button className="palette-tool sample-toggle" onClick={() => setMobilePreview(!mobilePreview)}>
          {mobilePreview ? <SlidersHorizontal size={15} /> : <Eye size={15} />}
          {mobilePreview ? '调色' : '预览'}
        </button>
        <button className="palette-apply" onClick={apply} disabled={!projectName}>
          <Check size={15} />
          应用到当前项目
        </button>
      </header>
      {message && (
        <div role="status" className="palette-message">
          {message}
          <button aria-label="关闭提示" onClick={() => setMessage('')}>
            <X size={14} />
          </button>
        </div>
      )}
      <div className="palette-body">
        <div className="palette-controls">
          <h1 id="settings-palette" tabIndex={-1}>
            配色生成器
          </h1>
          <div className="palette-project" title={projectName}>
            <FolderOpen size={15} />
            <span>{projectName || '请先打开项目'}</span>
          </div>
          <div className="segments palette-modes" role="group" aria-label="编辑配色模式">
            {Object.keys(modeLabel).map((m) => (
              <button
                key={m}
                aria-pressed={m === mode}
                onClick={() =>
                  update((next) => {
                    next.mode = m
                  })
                }
              >
                {m === 'light' ? <Sun size={15} /> : <Moon size={15} />}
                {modeLabel[m]}
              </button>
            ))}
          </div>
          <div className="palette-subtitle">配色预设</div>
          <Dropdown
            label="配色预设"
            className="palette-preset"
            trigger={
              <>
                <Swatches colors={core.map((id) => colors[id])} />
                <span>{preset?.label || '自定义配色'}</span>
              </>
            }
          >
            {choices.map((item) => (
              <button
                key={item.id}
                role="menuitemradio"
                aria-checked={item === preset}
                onClick={() => update((next) => engine.loadPreset(next, item.id, mode))}
              >
                <Swatches colors={item.swatches} />
                {item.label}
                {item === preset && <Check />}
              </button>
            ))}
          </Dropdown>
          <div className="palette-section-title">
            <h2>基础色</h2>
            <span>自动匹配文稿颜色</span>
          </div>
          <div className="palette-base" key={mode}>
            {core.map((id, i) => (
              <ColorField key={id} label={labels[i]} field={fields.get(id)} entry={entry} change={edit} />
            ))}
          </div>
          <button
            className="generate-pair"
            onClick={() =>
              update(
                (next) => {
                  next.mode = engine.counterpart(next, mode)
                },
                '已生成' + modeLabel[target] + '配色，保留了锁定项。',
              )
            }
          >
            <RefreshCw size={14} />
            生成对应的{modeLabel[target]}配色
          </button>
          <div className="palette-contrast" aria-label="颜色对比度">
            {contrastChecks(colors).map(([label, ratio]) => (
              <span
                key={label}
                className={ratio < 4.5 ? 'low' : ''}
                title={ratio < 4.5 ? '低于 4.5:1，建议调整' : '颜色对比度'}
              >
                {label}
                <b>{ratio.toFixed(2)}:1</b>
              </span>
            ))}
          </div>
          <AdvancedColors entry={entry} change={edit} unlock={unlock} />
        </div>
        <PalettePreview
          note={note}
          state={state}
          typography={typography}
          scale={scale}
          headings={headings}
          setHeadings={setHeadings}
        />
      </div>
    </main>
  )
}
