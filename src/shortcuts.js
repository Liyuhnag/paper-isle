import { useEffect, useState } from 'react'
import { pinyin } from 'pinyin-pro'
import { aiActions } from './ai-commands'

const key = 'paper-isle.shortcuts.v1'
const numbered = Object.fromEntries(
  [...'一二三四五六'].map((n, i) => ['markdown/' + n + '级标题', String(i + 1)]),
)
const aiAliases = Object.fromEntries(
  Object.values(aiActions).map(({ title, alias }) => ['ai/' + title, alias]),
)
const defaultAliases = { ...numbered, ...aiAliases }
const defaults = {
  markdown: '/',
  ai: '@',
  pinyin: true,
  instant: false,
  aiInstant: false,
  aliases: defaultAliases,
  prompts: {},
  hidden: [],
  custom: [],
}

export function validAlias(value) {
  return typeof value === 'string' && /^[\p{L}\p{N}]{1,16}$/u.test(value)
}

export function triggerSymbol(text) {
  const value = text.normalize('NFKC')
  return value.length === 1 && /[\p{P}\p{S}]/u.test(value) ? value : ''
}

function restore() {
  try {
    const value = JSON.parse(localStorage.getItem(key))
    if (!value) return defaults
    const markdown = triggerSymbol(value.markdown)
    const ai = triggerSymbol(value.ai)
    if (!markdown || !ai || markdown === ai) return defaults
    return {
      markdown,
      ai,
      pinyin: value.pinyin !== false,
      instant: value.instant === true,
      aiInstant: value.aiInstant === true,
      prompts: Object.fromEntries(
        Object.entries(value.prompts ?? {}).filter(
          ([action, text]) => Object.hasOwn(aiActions, action) && typeof text === 'string' && text.trim(),
        ),
      ),
      aliases: value.aliases
        ? {
            // Earlier versions only persisted Markdown aliases. Respect deliberate removals after migration.
            ...(!value.prompts ? aiAliases : {}),
            ...Object.fromEntries(
              Object.entries(value.aliases).filter(([k, v]) => /^(markdown|ai)\//.test(k) && validAlias(v)),
            ),
          }
        : defaultAliases,
      hidden: value.hidden.filter((item) => typeof item === 'string'),
      custom: value.custom.filter(
        (item) =>
          ['markdown', 'ai'].includes(item?.kind) &&
          typeof item.title === 'string' &&
          item.title.trim() &&
          typeof item.content === 'string' &&
          item.content.trim(),
      ),
    }
  } catch {
    return defaults
  }
}

export function useShortcuts() {
  const [prefs, setPrefs] = useState(restore)
  const [temporary, setTemporary] = useState(false)
  useEffect(() => {
    try {
      localStorage.setItem(key, JSON.stringify(prefs))
      setTemporary(false)
    } catch {
      setTemporary(true)
    }
  }, [prefs])
  const change = (patch) => setPrefs((previous) => ({ ...previous, ...patch }))
  return {
    prefs,
    change,
    temporary,
    isDefault:
      prefs.markdown === '/' &&
      prefs.ai === '@' &&
      prefs.pinyin &&
      !prefs.hidden.length &&
      !prefs.instant &&
      !prefs.aiInstant &&
      !Object.keys(prefs.prompts).length &&
      Object.keys(prefs.aliases).length === Object.keys(defaultAliases).length &&
      Object.keys(defaultAliases).every((k) => defaultAliases[k] === prefs.aliases[k]),
    reset: () => change({ ...defaults, custom: prefs.custom }),
  }
}

// Index complete syllables and initials once per title, including user-defined commands.
const spellings = new Map()
function matchesPinyin(term, query) {
  if (!spellings.has(term)) spellings.set(term, pinyin(term, { type: 'array', toneType: 'none' }))
  // A syllable may be typed in full or as an initial. Start at any word
  // boundary, so both 'bt' and 'erjibt' find 二级标题.
  let offsets = new Set()
  for (const syllable of spellings.get(term)) {
    offsets.add(0)
    const next = new Set()
    for (const offset of offsets) {
      if (syllable.startsWith(query.slice(offset))) return true
      if (query[offset] === syllable[0]) next.add(offset + 1)
      if (query.startsWith(syllable, offset)) next.add(offset + syllable.length)
    }
    offsets = next
  }
  return false
}
export function matchesCommand(cmd, query, usePinyin) {
  if (/^\d+$/.test(query)) return cmd.shortcut?.startsWith(query)
  if (!query || cmd.hint?.startsWith(query)) return true
  const terms = [cmd.title, ...(cmd.aliases || '').split(' ')].map((s) => s.toLowerCase().replace(/\s/g, ''))
  if (
    terms[0].includes(query) ||
    terms.slice(1).some((term) => term.startsWith(query)) ||
    cmd.shortcut?.startsWith(query)
  )
    return true
  return (
    usePinyin &&
    /^[a-z0-9]+$/.test(query) &&
    (cmd.readings?.some((s) => s.startsWith(query)) ||
      terms.some((term) => /\p{Script=Han}/u.test(term) && matchesPinyin(term, query)))
  )
}
