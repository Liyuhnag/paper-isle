import { useEffect, useState } from 'react'
import { useLocalFonts } from './local-fonts'
import { data, documentVariables, engine, newPalette, paletteColors, snapshot } from './palette'

const fonts = [
  { name: '霞鹜文楷', family: '"LXGW WenKai", "Kaiti SC", KaiTi, serif' },
  { name: '系统默认', family: 'var(--sans)' },
  { name: '宋体', family: '"Songti SC", SimSun, "Noto Serif CJK SC", serif' },
  { name: '楷体', family: '"Kaiti SC", STKaiti, KaiTi, cursive' },
]

const ink = {
  version: 1,
  name: '墨色',
  decoration: 'paper',
  align: 'center',
  sizes: [2, 1.7, 1.41, 1.18, 1.03, 0.94],
  weights: [700, 700, 700, 650, 550, 400],
  lineHeight: 1.9,
  light: {},
  dark: {},
}
const violet = {
  ...ink,
  name: '紫藤',
  light: { heading: '#6540b8', text: '#503e68', accent: '#7553ca', quote: '#714188' },
  dark: { heading: '#c9b2ff', text: '#e1d8f2', accent: '#b69bf5', quote: '#e2c6f6' },
}
const minimal = {
  ...ink,
  name: '极简',
  decoration: 'minimal',
  align: 'left',
  sizes: [2, 1.5, 1.3, 1.16, 1.06, 1],
  lineHeight: 1.75,
}
export const builtins = [
  violet,
  ink,
  minimal,
  {
    ...ink,
    name: '书页',
    decoration: 'book',
    align: 'left',
    sizes: [1.95, 1.46, 1.28, 1.16, 1.08, 1],
    lineHeight: 2,
    light: {
      paper: '#fcfaf5',
      text: '#443c35',
      heading: '#302b26',
      accent: '#916041',
      border: '#e3dccd',
      code: '#f3eee5',
    },
    dark: {
      paper: '#262422',
      text: '#e3ded5',
      heading: '#f5f1e8',
      accent: '#dcb892',
      border: '#514b43',
      code: '#35312e',
    },
  },
]

const paletteKeys = {
  paper: ['background-primary', 'bg-color'],
  text: ['text-normal', 'text-color'],
  heading: ['heading-color'],
  quote: ['blockquote-color'],
  accent: ['interactive-accent', 'color-accent', 'primary-color'],
  border: ['background-modifier-border', 'border-color'],
  code: ['code-background', 'code-block-bg'],
}
const modes = ['light', 'dark']
const literal = (s) =>
  typeof s === 'string' &&
  /^(#[\da-f]{3,8}|(?:rgb|hsl)a?\([\d.% ,/+-]+\))$/i.test(s) &&
  CSS.supports('color', s)
const between = (v, min, max) => Number.isFinite(v) && v >= min && v <= max

// Only validated, serializable values enter the editor, including on storage restore.
function normalize(input) {
  const fail = () => {
    throw Error('主题格式有误，请检查名称、字号和配色，或参考导出的 JSON。')
  }
  if (input?.version !== 1 || typeof input.name !== 'string' || !input.name.trim()) fail()
  const theme = { ...ink, name: cleanName(input.name.trim()).slice(0, 60) }
  const generated = input.generated || input.phycat
  if (generated) return paletteTheme(newPalette(false, generated), theme.name, input)
  if (input.h2Style === 'capsule') theme.h2Style = 'capsule'
  if (input.decoration !== undefined) {
    theme.decoration = input.decoration === 'phycat' ? 'paper' : input.decoration
    if (!['paper', 'minimal', 'book'].includes(theme.decoration)) fail()
  }
  if (input.align !== undefined) {
    if (!['center', 'left'].includes(input.align)) fail()
    theme.align = input.align
  }
  if (input.lineHeight !== undefined) {
    if (!between(input.lineHeight, 1.2, 3)) fail()
    theme.lineHeight = input.lineHeight
  }
  for (const [key, min, max] of [
    ['sizes', 0.8, 3.5],
    ['weights', 100, 900],
  ]) {
    const list = input[key]
    if (list === undefined) continue
    if (!Array.isArray(list) || list.length !== 6 || !list.every((v) => between(v, min, max))) fail()
    theme[key] = list
  }
  for (const mode of modes) {
    theme[mode] = {}
    for (const key of Object.keys(paletteKeys)) {
      const v = input[mode]?.[key]
      if (v === undefined) continue
      if (!literal(v)) fail()
      theme[mode][key] = v
    }
  }
  return theme
}

function readPalette(get, output) {
  for (const [key, aliases] of Object.entries(paletteKeys)) {
    const value = aliases.map(get).find(literal)
    if (value) output[key] = value
  }
}

export function paletteTheme(state, name, headings = {}) {
  return {
    ...ink,
    name,
    align: headings.align === 'left' ? 'left' : 'center',
    h2Style: headings.h2Style === 'capsule' ? 'capsule' : 'twin',
    sizes: ink.sizes.map((_, i) => parseFloat(data.previewDefaults['h' + (i + 1) + '-size'])),
    weights: [700, 700, 700, 700, 700, 700],
    light: paletteColors(state.modes.light.colors),
    dark: paletteColors(state.modes.dark.colors),
    generated: snapshot(state),
  }
}

function fromPreset(preset, name) {
  // Complete Style Settings palettes can be reopened in the generator. Keep
  // the original lightweight theme importer for older, partial theme files.
  if (
    modes.some((mode) => data.fields.every((field) => Object.hasOwn(preset || {}, engine.key(field, mode))))
  ) {
    const state = engine.initial()
    const result = engine.importJSON(state, preset)
    if (result.modes.length === 1) engine.counterpart(state, result.modes[0])
    return paletteTheme(state, name)
  }
  const theme = { ...ink, name, light: {}, dark: {} }
  for (const mode of modes) {
    readPalette((key) => preset?.['phycat-colors@@' + key + '@@' + mode], theme[mode])
  }
  if (!modes.some((mode) => Object.keys(theme[mode]).length)) throw Error('请选择支持的排版主题或配色预设。')
  return theme
}

// Parse in a detached sheet. Never apply imported selectors, URLs or @font-face.
function fromCSS(css, name) {
  const sheet = new CSSStyleSheet()
  sheet.replaceSync(css)
  const base = css.includes('--phycat-') ? ink : minimal
  const theme = {
    ...base,
    name: name === 'theme' ? '导入主题' : name,
    sizes: [...base.sizes],
    weights: [...base.weights],
    light: {},
    dark: {},
  }
  let found = false
  for (const rule of sheet.cssRules) {
    if (!rule.selectorText) continue
    const selector = rule.selectorText
    const get = (key) => rule.style.getPropertyValue('--' + key).trim()
    const isBase =
      /^(?:html|body|:root|\.theme-(?:dark|light)|#write|\.markdown-(?:preview-view|rendered))(?:$|[.,:\s])/.test(
        selector,
      )
    const heading = selector.match(/(?:^|\s)h([1-6])$/i)
    if (!isBase && !heading) continue
    if (isBase && !heading) {
      const palette = selector.includes('.theme-dark') ? theme.dark : theme.light
      readPalette(get, palette)
      const height = Number(get('line-height-normal') || rule.style.lineHeight)
      if (between(height, 1.2, 3)) {
        theme.lineHeight = height
        found = true
      }
    }
    for (let i = 1; i <= 6; i++) {
      const direct = Number(heading?.[1]) === i
      const size = (get('h' + i + '-size') || (direct && rule.style.fontSize) || '').match(
        /^([\d.]+)(em|rem|px)$/,
      )
      const ratio = size && Number(size[1]) / (size[2] === 'px' ? 16 : 1)
      if (between(ratio, 0.8, 3.5)) {
        theme.sizes[i - 1] = ratio
        found = true
      }
      const weight = Number(get('h' + i + '-weight') || (direct && rule.style.fontWeight))
      if (between(weight, 100, 900)) {
        theme.weights[i - 1] = weight
        found = true
      }
      if (direct && i === 1 && ['left', 'center'].includes(rule.style.textAlign)) {
        theme.align = rule.style.textAlign
        found = true
      }
    }
  }
  if (!found && !modes.some((mode) => Object.keys(theme[mode]).length))
    throw Error('未找到可用的标题字号、行高或主题变量。')
  return theme
}

export async function importTheme(file) {
  if (!/\.(css|json)$/i.test(file.name)) throw Error('请选择 .json 或 .css 文件。')
  if (file.size > 2 * 1024 * 1024) throw Error('主题文件须小于 2 MB。')
  const name = file.name.replace(/\.[^.]+$/, '')
  const text = (await file.text()).replace(/^\uFEFF/, '')
  if (/\.css$/i.test(file.name)) return normalize(fromCSS(text, name))
  let json
  try {
    json = JSON.parse(text)
  } catch {
    throw Error('JSON 解析失败，请检查文件内容。')
  }
  return normalize(json?.version === 1 ? json : fromPreset(json, name))
}

export function appearance(theme, dark) {
  return {
    'data-decoration': theme.decoration,
    'data-h1': !theme.generated && theme.align === 'center' ? 'title' : theme.align,
    'data-h2': theme.h2Style || 'twin',
    'data-tone': dark ? 'dark' : 'light',
  }
}

export function variables(theme, font, dark) {
  const style = {
    '--writing-font': font.family,
    '--writing-size': font === fonts[0] ? '17px' : '16px',
    '--writing-leading': theme.lineHeight,
    '--title-align': theme.align,
    '--document-size': theme.generated ? 'var(--h1-size)' : 'calc(var(--h1-size) * 1.18)',
  }
  theme.sizes.forEach((size, i) => {
    style['--h' + (i + 1) + '-size'] = size + 'em'
    style['--h' + (i + 1) + '-weight'] = theme.weights[i]
  })
  const palette = dark ? theme.dark : theme.light
  if (palette.paper) style['--preview-inset'] = '1em'
  for (const [key, value] of Object.entries(palette)) style['--writing-' + key] = value
  return theme.generated
    ? { ...style, ...documentVariables(theme.generated, dark ? 'dark' : 'light') }
    : style
}

// Resolve older theme names when restoring a saved selection or importing a legacy file.
function cleanName(name) {
  return name?.replace(/^phycat(?:\s*·\s*)?/i, '').trim() || '导入主题'
}
const storageKey = 'paper-isle.typography.v1'
const projectPalette = '项目配色'
const defaults = { theme: violet.name, font: fonts[0].name, custom: [], projects: {} }

function restore() {
  try {
    const saved = JSON.parse(localStorage.getItem(storageKey))
    if (!saved) return defaults
    // Use the previous global theme until a project gets its own selection.
    const previous = cleanName(saved.theme)
    const theme = !saved.version && previous === ink.name ? violet.name : previous
    const projects = {}
    for (const [key, value] of Object.entries(saved.projects || {})) {
      if (!/^(sample|local):/.test(key) || !value) continue
      try {
        const palette = value.palette && normalize({ ...value.palette, name: projectPalette })
        projects[key] = { theme: value.theme && cleanName(value.theme), dark: value.dark === true, palette }
      } catch {
        // A damaged project preference must not invalidate unrelated projects.
      }
    }
    return { theme, font: saved.font, custom: saved.custom.map(normalize), projects }
  } catch {
    return defaults
  }
}

export function useTypography(project) {
  const library = useLocalFonts(fonts)
  const [prefs, setPrefs] = useState(restore)
  const [temporary, setTemporary] = useState(false)
  useEffect(() => {
    try {
      localStorage.setItem(storageKey, JSON.stringify({ ...prefs, version: 3 }))
      setTemporary(false)
    } catch {
      setTemporary(true)
    }
  }, [prefs])
  const key = project?.preferenceKey
  const local = key ? prefs.projects[key] || {} : prefs
  const dark = local.dark ?? false
  const themes = [...builtins, ...prefs.custom]
  if (local.palette) themes.unshift(local.palette)
  const theme = themes.find((t) => t.name === (local.theme ?? prefs.theme)) || violet
  const font = library.fonts.find((f) => f.name === prefs.font) || fonts[0]
  // Fonts and imported themes form a shared library. Palette, selected theme
  // and day/night mode follow the open project, including after close/undo.
  function change(patch, shared = {}) {
    setPrefs((prev) => {
      if (!key) return { ...prev, ...shared, ...patch }
      const projects = { ...prev.projects, [key]: { ...prev.projects[key], ...patch } }
      return { ...prev, ...shared, projects }
    })
  }
  function selectFont(font) {
    library.clearError()
    change({}, { font })
  }
  function add(entry) {
    const names = new Set([projectPalette, ...themes.map((t) => t.name)])
    let name = entry.name
    let i = 2
    while (names.has(name)) name = entry.name.slice(0, 50) + ' (' + i++ + ')'
    change({ theme: name }, { custom: [...prefs.custom, { ...entry, name }] })
  }
  return {
    font,
    library,
    selectFont,
    importFont: (file) => library.add(file, selectFont),
    removeFont: font.face ? () => library.remove(font, selectFont) : null,
    theme,
    themes,
    temporary,
    change,
    add,
    dark,
    setDark: (dark) => change({ dark }),
    projectName: project?.name,
    projectPalette: local.palette,
    applyPalette(state, headings) {
      if (key)
        change({
          theme: projectPalette,
          palette: paletteTheme(state, projectPalette, headings),
          dark: state.mode === 'dark',
        })
    },
    appearance: appearance(theme, dark),
    style: variables(theme, font, dark),
    isDefault: theme === violet && font === fonts[0],
    reset: () => {
      library.clearError()
      change({ theme: violet.name }, { font: fonts[0].name })
    },
    remove: prefs.custom.includes(theme)
      ? () => change({ theme: violet.name }, { custom: prefs.custom.filter((t) => t !== theme) })
      : null,
  }
}
