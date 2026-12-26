import { EditorState } from '@codemirror/state'
import { EditorView, lineNumbers, highlightActiveLine, highlightActiveLineGutter } from '@codemirror/view'
import {
  HighlightStyle,
  syntaxHighlighting,
  foldGutter,
  indentUnit,
  indentOnInput,
  bracketMatching,
} from '@codemirror/language'
import { yaml } from '@codemirror/lang-yaml'
import { xml } from '@codemirror/lang-xml'
import { tags } from '@lezer/highlight'
import { parser } from '@lezer/markdown'
import { formats } from './formats'

const languages = { yaml: yaml(), xml: xml({ autoCloseTags: false }) }
const colors = HighlightStyle.define([
  { tag: [tags.comment, tags.processingInstruction, tags.documentMeta], class: 'syntax-comment' },
  { tag: [tags.definition(tags.propertyName), tags.tagName], class: 'syntax-key' },
  { tag: [tags.attributeName, tags.labelName, tags.typeName], class: 'syntax-attribute' },
  { tag: [tags.string, tags.attributeValue, tags.character], class: 'syntax-string' },
  { tag: [tags.bool, tags.null, tags.number, tags.keyword], class: 'syntax-value' },
  { tag: [tags.angleBracket, tags.separator, tags.bracket, tags.definitionOperator], class: 'syntax-symbol' },
  { tag: tags.invalid, class: 'syntax-invalid' },
])
export function sourceExtensions(type) {
  return [
    languages[type],
    syntaxHighlighting(colors),
    lineNumbers(),
    foldGutter(),
    highlightActiveLine(),
    highlightActiveLineGutter(),
    bracketMatching(),
    indentUnit.of('  '),
    EditorState.tabSize.of(2),
    indentOnInput(),
    EditorView.contentAttributes.of({ 'aria-label': formats[type].name + ' 源码', spellcheck: 'false' }),
  ]
}

// Parse structure only when the outline is shown. A YAML comment is not a heading.
export function outline(text, type) {
  const entries = []
  if (type === 'markdown') {
    // A shell or Python comment in a fenced block is not a document heading.
    parser.parse(text).iterate({
      enter({ name, from, to }) {
        if (name === 'FencedCode' || name === 'CodeBlock') return false
        if (!/^(ATX|Setext)Heading/.test(name)) return
        const content = text.slice(from, to)
        const label = name.startsWith('Setext')
          ? content.slice(0, content.lastIndexOf('\n')).trim().replace(/\s+/g, ' ')
          : content.replace(/^#+\s*/, '').replace(/\s+#+\s*$/, '')
        if (label) entries.push({ depth: Number(name.at(-1)) - 1, index: from, label })
      },
    })
    return entries
  }
  const container = type === 'yaml' ? 'Pair' : 'Element'
  let depth = 0
  languages[type].language.parser.parse(text).iterate({
    enter(node) {
      if (node.name !== container) return
      const name = type === 'yaml' ? node.node.getChild('Key') : node.node.firstChild?.getChild('TagName')
      if (name && name.to > name.from)
        entries.push({
          index: node.from,
          depth: Math.min(depth, 7),
          label: text.slice(name.from, name.to),
        })
      depth++
    },
    leave(node) {
      if (node.name === container) depth--
    },
  })
  return entries
}
