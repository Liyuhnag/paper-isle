import { outline } from './structured'
import { fileType } from './formats'

const unescape = (value) => value.replace(/\\([!-/:-@[-`{-~])/g, '$1').replaceAll('&amp;', '&')
const textOf = (part, slice) => (part ? slice(part.from, part.to) : '')
const key = (s) => s.trim().replace(/\s+/g, ' ').toLowerCase()

export function destination(node, slice, references) {
  // GFM can also recognize a URL in the visible label of [url](target).
  const end =
    node.name === 'Link' || node.name === 'Image' ? node.getChildren('LinkMark')[1]?.from : undefined
  const url = node.getChildren('URL').find((part) => end === undefined || part.from > end)
  const title = node.getChild('LinkTitle')
  if (!url) {
    const label = textOf(node.getChild('LinkLabel'), slice).slice(1, -1)
    const implicit = end && slice(node.firstChild.to, end)
    return references?.get(key(label || implicit || ''))
  }
  return {
    href: unescape(textOf(url, slice).replace(/^<(.*)>$/, '$1')),
    title: unescape(textOf(title, slice).slice(1, -1)),
  }
}
export function referenceMap(tree, slice) {
  const result = new Map()
  tree.iterate({
    enter(part) {
      if (part.name !== 'LinkReference') return
      const node = part.node
      const label = key(textOf(node.getChild('LinkLabel'), slice).slice(1, -1))
      if (label && !result.has(label)) result.set(label, destination(node, slice))
    },
  })
  return result
}

export function linkAttributes({ href, title }) {
  if (/^www\./i.test(href)) href = 'https://' + href
  if (/^[^\s/:@]+@[^\s/:@]+\.[^\s/:@]+$/.test(href)) href = 'mailto:' + href
  return { 'data-href': href, 'data-link-title': title || '', role: 'link', tabindex: '0' }
}

function decode(value) {
  try {
    return decodeURIComponent(value)
  } catch {
    return value
  }
}

// Resolve against the opened project's relative paths only. No filesystem URL
// is ever constructed from a document string.
export function projectPath(folder, href) {
  const clean = decode(href.split(/[?#]/, 1)[0]).replaceAll('\\', '/')
  if (!clean || /^[a-z][a-z\d+.-]*:|^\/\//i.test(clean)) return null
  const parts = folder && !clean.startsWith('/') ? folder.split('/') : []
  for (const item of clean.split('/')) {
    if (!item || item === '.') continue
    if (item === '..') {
      if (!parts.length) return null
      parts.pop()
    } else parts.push(item)
  }
  return parts.join('/')
}

function headingSlug(value) {
  return value
    .trim()
    .toLowerCase()
    .replace(/[*~`]/g, '')
    .replace(/[^\p{L}\p{N}\s_-]/gu, '')
    .replace(/\s+/g, '-')
}

export function resolveLink(element, project, doc) {
  const href = element.dataset.href.trim()
  const title = element.dataset.linkTitle
  const broken = (reason) => ({ href, title: reason, error: true })
  // oxlint-disable-next-line no-control-regex -- Reject embedded controls before URL parsing.
  if (!href || /[\u0000-\u001f]/.test(href)) return broken('链接地址无效')
  if (/^[a-z][a-z\d+.-]*:/i.test(href)) {
    try {
      const url = new URL(href)
      if (!['http:', 'https:', 'mailto:'].includes(url.protocol)) return broken('不支持这种链接')
      return { href: url.href, title: title || url.host || '发送邮件', external: true }
    } catch {
      return broken('链接地址无效')
    }
  }
  const path = projectPath(doc.folder, href)
  const fragment = decode(href.split('#').slice(1).join('#'))
  const target = href.startsWith('#')
    ? doc
    : project.files.find((f) => f.path === path) ||
      (path && project.files.find((f) => f.path === path + '.md'))
  if (!target) return broken('项目中未找到该文件')
  let offset = 0
  if (fragment) {
    if (fileType(target.filename) !== 'markdown') return broken('该文件没有对应的章节')
    const headings = outline(target.text, 'markdown')
    const match =
      headings.find((h) => h.label === fragment) ||
      headings.find((h) => headingSlug(h.label) === headingSlug(fragment))
    if (!match) return broken('未找到对应的标题')
    offset = match.index
  }
  const excerpt = target.text
    .slice(offset, offset + 380)
    .replace(/^#+[^\n]*\n?/, '')
    .replace(/!\[.*?\]\(.*?\)/g, '')
    .replace(/\[([^\]]+)\]\([^)]+\)/g, '$1')
    .replace(/^[>\s#-]+/gm, '')
    .replace(/[*_`~]/g, '')
    .replace(/\s+/g, ' ')
    .trim()
    .slice(0, 95)
  return {
    href: target.path + (fragment ? '#' + fragment : ''),
    title: title || fragment || target.filename,
    excerpt,
    target,
    offset,
  }
}
