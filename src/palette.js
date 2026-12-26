// Phycat 0.3.10 owns the color math, opacity rules and Style Settings keys.
import math from '../assets/palette/palette.js'
import data from '../assets/palette/palette-data.js'

export { math, data }
export const engine = math.createEngine(data)
export const modes = ['light', 'dark']
export const core = math.coreIds
export const fields = new Map(data.fields.map((field) => [field.id, field]))
export function newPalette(dark, saved) {
  const state = engine.initial()
  if (saved) {
    // Revalidate on restore as well as import. Only registered colors enter the editor.
    const { count } = engine.importJSON(state, saved.values)
    if (count !== data.fields.length * 2) throw Error('配色数据不完整。')
    for (const mode of modes) {
      const entry = state.modes[mode]
      const locks = saved.locked?.[mode] || []
      if (!Array.isArray(locks)) throw Error('配色锁定信息格式有误。')
      entry.locked = new Set(locks.filter((id) => fields.has(id) && !core.includes(id)))
      const preset = data.presets.find((item) => item.mode === mode && item.id === saved.preset?.[mode])
      entry.preset =
        preset && data.fields.every((f) => preset.values[engine.key(f, mode)] === entry.colors[f.id])
          ? preset.id
          : ''
    }
  } else {
    engine.loadPreset(state, 'mauve', 'light')
    engine.counterpart(state, 'light')
  }
  state.mode = dark ? 'dark' : 'light'
  return state
}

export function snapshot(state) {
  const { light, dark } = state.modes
  return {
    values: engine.exportJSON(state, 'both'),
    locked: { light: [...light.locked], dark: [...dark.locked] },
    preset: { light: light.preset, dark: dark.preset },
  }
}

export function paletteColors(colors) {
  return {
    paper: colors['bg-color'],
    text: colors['text-color'],
    heading: colors.h1,
    accent: colors['primary-color'],
    quote: colors['text-color-secondary'],
    border: colors['border-color'],
    code: colors['code-block-bg'],
  }
}

// Keep compatibility keys inside the engine. Only expose colors the editor actually uses.
const documentKeys = [
  'primary-color',
  'secondary-color',
  'text-color-secondary',
  'select-text-bg-color',
  'h1',
  'h2',
  'h3',
  'h4',
  'h5',
  'h6',
  'h1-underline-color',
  'phycat-h1-box-shadow',
  'phycat-h2-gradient-start',
  'phycat-h2-gradient-middle',
  'phycat-h2-gradient-end',
  'phycat-h2-color',
  'phycat-h2-background',
  'phycat-h2-radial-color',
  'h2-shadow-color',
  'h2-shadow-hover',
  'phycat-h2-border-top',
  'phycat-h2-radial-hover',
  'phycat-h2-hover-box-shadow',
  'hover-background-color',
  'light-light',
  'light-deep',
  'phycat-strikethrough-color',
  'checkmark-color',
  'checkbox-bg-unchecked',
  'checkbox-border-unchecked',
  'table-bg',
  'table-border-inner',
  'table-row-hover-bg',
  'code-block-header-bg',
  'code-normal',
  'code-keyword',
  'code-function',
  'code-property',
  'code-string',
  'code-comment',
  'code-value',
  'code-punctuation',
  'phycat-blockquote-background',
]
const labels = {
  'text-color-secondary': '引用文字',
  'light-deep': '行内代码文字',
  'phycat-blockquote-background': '引用背景（深色）',
  'hover-background-color': '引用悬停背景（深色）',
  'phycat-strikethrough-color': '删除线文字',
}
const groups = {
  正文与引用: [
    'text-color-secondary',
    'select-text-bg-color',
    'light-deep',
    'phycat-strikethrough-color',
    'phycat-blockquote-background',
    'hover-background-color',
    'border-color',
  ],
  标题文字: ['h1', 'h2', 'h3', 'h4', 'h5', 'h6'],
  标题装饰: documentKeys.filter((id) => /^(?:phycat-)?h[12]-/.test(id)).concat('light-light'),
  代码块: ['code-block-bg', ...documentKeys.filter((id) => id.startsWith('code-'))],
  表格与清单: documentKeys.filter((id) => /^(table-|check)/.test(id)),
}
export const advanced = Object.entries(groups).map(([label, ids]) => ({
  label,
  items: ids.map((id) => ({ ...fields.get(id), label: labels[id] || fields.get(id).label, subgroup: '' })),
}))

export function documentVariables(saved, mode) {
  const result = {}
  for (const id of documentKeys) {
    result['--palette-' + id.replace(/^phycat-/, '')] = saved.values[engine.key(fields.get(id), mode)]
  }
  return result
}

export function contrastChecks(colors) {
  const rgba = (id) => math.parse(colors[id])
  const paper = rgba('bg-color')
  const primary = rgba('primary-color')
  return [
    ['正文', math.contrast(rgba('text-color'), paper)],
    ['次要文字', math.contrast(rgba('text-color-secondary'), paper)],
    ['代码注释', math.contrast(rgba('code-comment'), math.composite(rgba('code-block-bg'), paper))],
    [
      '主色上文字',
      Math.max(math.contrast(math.parse('#fff'), primary), math.contrast(math.parse('#000'), primary)),
    ],
  ]
}
