import { useLayoutEffect, useRef, useState } from 'react'
import { Compartment, StateEffect, StateField } from '@codemirror/state'
import { EditorView, Decoration, keymap, drawSelection, placeholder } from '@codemirror/view'
import { defaultKeymap, history, historyKeymap, isolateHistory, indentWithTab } from '@codemirror/commands'
import { markdown, markdownKeymap } from '@codemirror/lang-markdown'
import { syntaxTree, codeFolding } from '@codemirror/language'
import { GFM } from '@lezer/markdown'
import { sourceExtensions } from './structured'
import { listRenderer, indentList } from './lists'
import { TablePreview } from './table'
import { tableWidths } from './table-widths'
import { EditorMenu } from './editor-menu'
import { describeTarget } from './editor-operations'
import { TableMenu } from './table-menu'
import { codeFolds, codeLanguages, codeHighlighting, codeKeymap, decorateCode } from './code-block'
import { hasCodePadding } from './inline-code'
import { commandTrigger } from './commands'
import { agentTargets } from './context'
import { destination, referenceMap, linkAttributes } from './targets'
import { Picture, pictureSource, pictureWidth, media } from './pictures'
import { useDocumentActions } from './document-actions'

const mediaSlot = new Compartment()
const sourceMode = StateEffect.define()
const editorFocus = StateEffect.define()

function render(state, focused, source) {
  const { doc, selection } = state
  const current = focused && selection.main.empty ? doc.lineAt(selection.main.head).number : 0
  const ranges = []
  const atomic = []
  // QuoteMark nodes alone miss lazy continuation lines and repeat on nested quotes.
  const quotes = new Map()
  const line = (row, cls) => ranges.push(Decoration.line({ class: cls }).range(row.from))
  const replace = (from, to, widget) => {
    if (to > from) ranges.push(Decoration.replace({ widget }).range(from, to))
  }
  const mark = (from, to, cls) => {
    if (to > from) ranges.push(Decoration.mark({ class: cls }).range(from, to))
  }
  if (!source) {
    for (let i = 1; i <= doc.lines; i++) {
      const row = doc.line(i)
      if (!row.length && current !== i) line(row, 'gap')
      if (!row.length && doc.length && current === i) line(row, 'empty-line')
    }
  }
  const slice = (from, to) => doc.sliceString(from, to)
  const tree = syntaxTree(state)
  let references
  function target(node) {
    if (!node.getChild('URL')) references ??= referenceMap(tree, slice)
    return destination(node, slice, references)
  }
  const lists = !source && listRenderer(state, current, ranges, replace, mark)
  tree.iterate({
    leave(node) {
      if (lists) lists.leave(node)
    },
    enter(node) {
      if (lists) lists.enter(node)
      const { name, from, to } = node
      const row = doc.lineAt(from),
        active = row.number === current || source
      if (name === 'Blockquote' && !source) {
        const last = doc.lineAt(to).number
        for (let i = row.number; i <= last; i++) {
          const quote = quotes.get(i)
          if (quote) quote.depth++
          else quotes.set(i, { depth: 1, first: i === row.number, last: i === last })
        }
      } else if (name === 'Table' && !source) {
        // An inline replacement leaves cursor positions on both sides, even at document edges.
        const widget = new TablePreview(node.node, doc, state.field(tableWidths).get(row.to))
        const table = Decoration.replace({ widget }).range(row.from, to)
        ranges.push(table)
        atomic.push(table)
        return false
      } else if (/^(ATX|Setext)Heading/.test(name)) {
        if (source) mark(from, to, 'src-heading')
        else {
          const level = name.at(-1)
          const isTitle = level === '1' && row.number === 1
          ranges.push(
            Decoration.line({
              class: quotes.has(row.number)
                ? 'quote-heading'
                : 'heading level' + level + (isTitle ? ' document-title' : ''),
              attributes: { role: 'heading', 'aria-level': level, 'data-level': 'H' + level },
            }).range(row.from),
          )
          // Keep theme ornaments separate from the editable Markdown delimiters.
          if (level === '1' || level === '2') {
            const [opening, closing] = node.node.getChildren('HeaderMark')
            const start = opening?.from === from ? opening.to : from
            const title = doc.sliceString(start, closing?.from ?? row.to)
            mark(
              start + title.length - title.trimStart().length,
              start + title.trimEnd().length,
              'heading-ink',
            )
          }
          if (name.startsWith('Setext') && doc.lineAt(to).number !== current) {
            line(doc.lineAt(to), 'setext-mark')
          }
        }
      } else if (name === 'HeaderMark' || name === 'QuoteMark') {
        if (!active) replace(from, to + (doc.sliceString(to, to + 1) === ' ' ? 1 : 0))
        else mark(from, to, 'syntax')
      } else if (name === 'Image') {
        const asset = target(node.node)
        const end = node.node.getChildren('LinkMark')[1]?.from
        const editing = active && selection.main.head >= from && selection.main.head <= to
        if (asset && end && !source && !editing) {
          const alt = slice(from + 2, end).replace(/\\([\\[\]])/g, '$1')
          const size = pictureWidth(doc, to)
          const block = row.from === from && row.to === size.to
          if (block) line(row, 'picture')
          const file = pictureSource(state.facet(media), asset.href)
          replace(from, size.to, new Picture(file, alt, asset.href, asset.title, block, size.width))
        } else mark(from, to, 'syntax')
        return false
      } else if (
        name === 'Link' ||
        name === 'Autolink' ||
        (name === 'URL' && !['Link', 'Autolink', 'LinkReference'].includes(node.node.parent?.name))
      ) {
        const bare = name === 'URL'
        const link = bare ? { href: slice(from, to) } : target(node.node)
        const end = bare ? to : node.node.getChildren('LinkMark')[1]?.from
        const editing = active && selection.main.head >= from && selection.main.head <= to
        if (link && end && (bare || end > from + 1) && !source && !editing) {
          const start = bare ? from : from + 1
          replace(from, start)
          replace(end, to)
          if (start < end)
            ranges.push(
              Decoration.mark({ class: 'link', attributes: linkAttributes(link) }).range(start, end),
            )
        } else mark(from, to, 'link')
        // Still visit emphasis and code in the label.
      } else if (name === 'FencedCode' || name === 'CodeBlock') {
        if (!source) decorateCode(node.node, state, current, ranges, atomic)
        return false
      } else if (name === 'HorizontalRule' && !active) {
        line(row, 'rule')
        replace(from, to)
      } else if (['StrongEmphasis', 'Emphasis', 'Strikethrough'].includes(name)) {
        // Style the text between paired delimiters, including on the active line.
        const span = node.node
        mark(span.firstChild.to, span.lastChild.from, name)
      } else if (name === 'InlineCode') {
        const span = node.node
        const begin = span.firstChild.to
        const end = span.lastChild.from
        const editing = source || (current && from < selection.main.head && selection.main.head < to)
        const pad = !editing && hasCodePadding(doc.sliceString(begin, end)) ? 1 : 0
        if (editing) {
          mark(from, begin, 'syntax')
          mark(end, to, 'syntax')
        } else {
          replace(from, begin + pad)
          replace(end - pad, to)
        }
        ranges.push(Decoration.mark({ tagName: 'code', class: name }).range(begin + pad, end - pad))
      } else if (['EmphasisMark', 'StrikethroughMark'].includes(name)) {
        if (!active) replace(from, to)
        else mark(from, to, 'syntax')
      }
    },
  })
  for (const [i, { depth, first, last }] of quotes) {
    const row = doc.line(i)
    const cls = ['quote']
    if (first) cls.push('quote-start')
    if (last) cls.push('quote-end')
    if (!first && !last && current !== i && /^[> \t]+$/.test(row.text)) cls.push('quote-gap')
    const attributes = { 'data-quote-depth': String(depth) }
    if (depth > 1) attributes.style = '--quote-levels:' + Math.min(depth - 1, 4)
    ranges.push(Decoration.line({ class: cls.join(' '), attributes }).range(row.from))
  }
  return { ranges: Decoration.set(ranges, true), atomic: Decoration.set(atomic) }
}

// A blank line keeps the next paragraph outside the quote, even under Markdown's lazy continuation rule.
function exitEmptyQuote(view) {
  const { doc, selection } = view.state
  if (!selection.main.empty || view.state.field(livePreview).source) return false
  const row = doc.lineAt(selection.main.head)
  if (row.to !== selection.main.head || !/^(?: {0,3}>)+[ \t]*$/.test(row.text)) return false
  const quote = syntaxTree(view.state).resolveInner(row.from + row.text.indexOf('>'), 1).parent
  if (quote?.name !== 'Blockquote') return false
  const insert = quote.from < row.from ? '\n' : ''
  view.dispatch({
    changes: { from: row.from, to: row.to, insert },
    selection: { anchor: row.from + insert.length },
    scrollIntoView: true,
    userEvent: 'input',
  })
  return true
}

const livePreview = StateField.define({
  create(state) {
    return { focused: false, source: false, ...render(state, false, false) }
  },
  update(prev, tr) {
    let { focused, source } = prev
    for (const effect of tr.effects) {
      if (effect.is(sourceMode)) source = effect.value
      if (effect.is(editorFocus)) focused = effect.value
    }
    if (
      focused === prev.focused &&
      source === prev.source &&
      !tr.docChanged &&
      !tr.selection &&
      tr.state.field(codeFolds) === tr.startState.field(codeFolds) &&
      tr.state.field(tableWidths) === tr.startState.field(tableWidths) &&
      tr.startState.facet(media) === tr.state.facet(media) &&
      syntaxTree(tr.startState) === syntaxTree(tr.state)
    )
      return prev
    return { focused, source, ...render(tr.state, focused, source) }
  },
  provide: (field) => [
    EditorView.decorations.from(field, (value) => value.ranges),
    EditorView.atomicRanges.of((view) => view.state.field(field).atomic),
  ],
})

function toggleEmphasis(view, mark) {
  const { doc, selection } = view.state
  const { from, to } = selection.main
  const text = doc.sliceString(from, to)
  const surrounded =
    from >= mark.length &&
    doc.sliceString(from - mark.length, from) === mark &&
    doc.sliceString(to, to + mark.length) === mark
  const insert = surrounded ? text : text || '文字'
  const start = surrounded ? from - mark.length : from + mark.length
  view.dispatch({
    changes: surrounded
      ? { from: start, to: to + mark.length, insert }
      : { from, to, insert: mark + insert + mark },
    selection: { anchor: start, head: start + insert.length },
  })
}

export function insertText(view, content, range = view.state.selection.main) {
  const { from, to } = range
  view.dispatch({
    changes: { from, to, insert: content },
    selection: { anchor: from + content.length },
    scrollIntoView: true,
  })
  view.focus()
}

export function jump(view, offset) {
  view.dispatch({
    selection: { anchor: offset },
    effects: EditorView.scrollIntoView(offset, { y: 'start', yMargin: 24 }),
  })
}

const formatSlot = new Compartment()
const shortcutSlot = new Compartment()
function shortcutExtensions(type, onCommand, markdown, ai, tip) {
  return [commandTrigger(onCommand, type, markdown, ai), placeholder(tip)]
}
function formatExtensions(type) {
  if (type !== 'markdown') return sourceExtensions(type)
  return [
    markdown({ extensions: [GFM], addKeymap: false, codeLanguages }),
    codeHighlighting,
    codeFolding({ placeholderText: '  …  ' }),
    EditorView.lineWrapping,
    EditorView.contentAttributes.of({ 'aria-label': 'Markdown 正文', spellcheck: 'false' }),
    keymap.of([
      ...codeKeymap(livePreview),
      { key: 'Enter', run: exitEmptyQuote },
      ...['bold', 'italic'].map((style) => ({
        key: style === 'bold' ? 'Mod-b' : 'Mod-i',
        run: (v) => {
          toggleEmphasis(v, style === 'bold' ? '**' : '*')
          return true
        },
      })),
      { key: 'Tab', run: (view) => indentList(view, false), shift: (view) => indentList(view, true) },
      ...markdownKeymap,
    ]),
    EditorView.focusChangeEffect.of((_, focus) => editorFocus.of(focus)),
    livePreview,
  ]
}

// Tauri assigns a fresh nonce to the bundled stylesheet on each navigation.
// CodeMirror installs its own stylesheet in the same document.
const editorStyles = EditorView.cspNonce.of(document.querySelector('style[nonce]')?.nonce || '')

// The color preview uses exactly the same Markdown decorations as a note.
// Its example has its own state and cannot write to the user's document.
export function DocumentSample({ text, cover, folder, images }) {
  const host = useRef(null)
  useLayoutEffect(() => {
    const view = new EditorView({
      parent: host.current,
      doc: text,
      extensions: [
        editorStyles,
        tableWidths,
        codeFolds,
        media.of({ cover, folder, images }),
        ...formatExtensions('markdown'),
        EditorView.editable.of(false),
        EditorView.contentAttributes.of({ inert: '' }),
      ],
    })
    return () => view.destroy()
  }, [text, cover, folder, images])
  return <div ref={host} data-format="markdown" className="journal palette-paper" aria-label="文稿配色预览" />
}

export function Journal({
  text,
  chat,
  widths,
  folded,
  cover,
  doc,
  project,
  onNavigate,
  notify,
  attachImages,
  type,
  source,
  viewRef,
  onEdit,
  onSelect,
  onCommand,
  ask,
  search,
  picture,
  shortcuts,
}) {
  const { markdown, ai } = shortcuts
  const tip =
    type === 'markdown' ? markdown + ' Markdown 语法　' + ai + ' AI 助手' : '输入 ' + ai + ' 唤起 AI 助手'
  const host = useRef(null)
  const configured = useRef(type)
  const loaded = useRef(doc.diskRevision)
  const { folder } = doc
  const { images } = project
  const remoteBase = project.saveStorage && project.storage.mode === 'cloud' ? project.storage.base : ''
  const actions = useDocumentActions({
    doc,
    project,
    viewRef,
    onNavigate,
    notify,
    attachImages,
    source,
    type,
  })
  const [popup, setPopup] = useState(null)
  const close = () => setPopup(null)
  useLayoutEffect(close, [text, source, type])
  function showMenu(event, quickAsk = false) {
    const view = viewRef.current
    if (!view || view.composing || event.nativeEvent.isComposing) return
    const cell = event.target.closest('.md-table td, .md-table th')
    if (quickAsk && cell) return
    event.preventDefault()
    event.stopPropagation()
    actions.clear()
    onCommand(null)
    const keyboard = event.type === 'keydown' || (!event.clientX && !event.clientY)
    const { state } = view
    const selection = state.selection.main
    const pos = keyboard ? view.coordsAtPos(selection.head) : null
    const rect = cell?.getBoundingClientRect() || pos || event.target.getBoundingClientRect()
    const x = keyboard ? rect.left + 6 : event.clientX
    const y = keyboard ? rect.bottom + 3 : event.clientY
    const anchor = { x, y, keyboard, snapshot: state.doc }
    if (cell) {
      cell.focus({ preventScroll: true })
      setPopup({ ...anchor, cell })
      return
    }
    const row = event.target.closest('.cm-line')
    const atom =
      event.target.closest('.md-picture, [data-href], .code-bar') ||
      (row?.querySelector('.cm-foldPlaceholder, .code-bar') ? row : null)
    const point = atom
      ? view.posAtDOM(atom)
      : keyboard
        ? selection.head
        : (view.posAtCoords({ x, y }, false) ?? selection.head)
    const selected = !selection.empty && (keyboard || (selection.from <= point && selection.to >= point))
    const range = selected ? { from: selection.from, to: selection.to } : { from: point, to: point }
    const info = describeTarget(state, point, type)
    if (quickAsk) {
      close()
      ask('ask', {
        ...(selected ? range : info.block),
        point,
        paragraph: !selected && info.block.from !== info.block.to,
      })
      return
    }
    const img = atom?.querySelector('img')
    const image = img && {
      src: img.src,
      alt: img.alt,
      filename: img.dataset.filename,
      caption: atom.querySelector('.picture-caption')?.textContent || img.alt,
    }
    setPopup({ ...anchor, ...info, point, range, image })
  }
  useLayoutEffect(() => {
    const view = new EditorView({
      parent: host.current,
      doc: text,
      extensions: [
        editorStyles,
        tableWidths.init(() => widths ?? new Map()),
        codeFolds.init(() => folded ?? new Set()),
        mediaSlot.of(media.of({ cover, folder, images, remoteBase })),
        formatSlot.of(formatExtensions(type)),
        shortcutSlot.of(shortcutExtensions(type, onCommand, markdown, ai, tip)),
        history(),
        drawSelection(),
        keymap.of([...defaultKeymap, ...historyKeymap, indentWithTab]),
        chat?.anchors?.text === text ? agentTargets.init(() => chat.anchors.field) : agentTargets,
        EditorView.updateListener.of((update) => {
          const sizes = update.state.field(tableWidths)
          const folds = update.state.field(codeFolds)
          if (
            update.docChanged ||
            sizes !== update.startState.field(tableWidths) ||
            folds !== update.startState.field(codeFolds)
          )
            onEdit(update.state.doc.toString(), sizes, folds)
          if (update.docChanged || update.selectionSet) {
            const { from, to, head } = update.state.selection.main
            const row = update.state.doc.lineAt(head)
            onSelect({ from, to, line: row.number, col: head - row.from + 1 })
          }
        }),
      ],
    })
    viewRef.current = view
    const measure = () => view.requestMeasure()
    document.fonts.addEventListener('loadingdone', measure)
    return () => {
      document.fonts.removeEventListener('loadingdone', measure)
      if (project.nativeId) {
        const field = view.state.field(agentTargets)
        chat.anchors = field.targets.size ? { field, text: view.state.doc.toString() } : null
      }
      view.destroy()
      viewRef.current = null
    }
  }, [])
  useLayoutEffect(() => {
    if (loaded.current === doc.diskRevision) return
    loaded.current = doc.diskRevision
    const view = viewRef.current
    const old = view.state.doc.toString()
    if (old === text) return
    // One undoable, minimal replacement preserves unaffected anchors.
    let from = 0
    let end = 0
    const length = Math.min(old.length, text.length)
    while (from < length && old[from] === text[from]) from++
    while (end < length - from && old[old.length - end - 1] === text[text.length - end - 1]) end++
    view.dispatch({
      annotations: isolateHistory.of('full'),
      changes: { from, to: old.length - end, insert: text.slice(from, text.length - end) },
    })
  }, [doc.diskRevision])
  useLayoutEffect(() => {
    const view = viewRef.current
    // Keep the selection, history and Agent markers when changing the file extension.
    if (configured.current !== type) {
      view.dispatch({ effects: formatSlot.reconfigure(formatExtensions(type)) })
      configured.current = type
    }
    if (type === 'markdown') view.dispatch({ effects: sourceMode.of(source) })
  }, [type, source])
  useLayoutEffect(() => {
    const view = viewRef.current
    const previous = view.state.facet(media)
    if (
      previous.folder !== folder ||
      previous.images !== images ||
      previous.cover !== cover ||
      previous.remoteBase !== remoteBase
    )
      view.dispatch({ effects: mediaSlot.reconfigure(media.of({ cover, folder, images, remoteBase })) })
  }, [folder, images, cover, remoteBase])
  useLayoutEffect(() => {
    viewRef.current.dispatch({
      effects: shortcutSlot.reconfigure(shortcutExtensions(type, onCommand, markdown, ai, tip)),
    })
  }, [type, onCommand, markdown, ai, tip])
  return (
    <>
      <div
        className={'journal' + (type !== 'markdown' ? ' structured' : source ? ' source' : '')}
        data-format={type}
        style={{ '--command-tip': JSON.stringify(tip) }}
        ref={host}
        {...actions.events}
        onMouseDownCapture={(event) => {
          if (
            (event.button === 2 || (event.ctrlKey && event.button === 0)) &&
            !event.target.closest('.md-table')
          ) {
            // Prevent the webview from collapsing a text selection before contextmenu.
            event.preventDefault()
            event.stopPropagation()
            return
          }
          if (actions.intercept(event)) return
          const line = event.target.closest('.code-empty')
          if (!line) return
          event.preventDefault()
          event.stopPropagation()
          const view = viewRef.current
          const from = view.posAtDOM(line)
          view.dispatch({ changes: { from, insert: '\n' }, selection: { anchor: from }, userEvent: 'input' })
          view.focus()
        }}
        onContextMenuCapture={(event) => showMenu(event)}
        onKeyDownCapture={(event) => {
          if (event.key === 'ContextMenu' || (event.shiftKey && event.key === 'F10')) showMenu(event)
          else if (
            (event.metaKey || event.ctrlKey) &&
            event.key.toLowerCase() === 'j' &&
            !event.altKey &&
            !event.shiftKey
          )
            showMenu(event, true)
          else actions.events.onKeyDownCapture(event)
        }}
      />
      {actions.overlay}
      {popup &&
        popup.snapshot === viewRef.current?.state.doc &&
        (popup.cell ? (
          <TableMenu anchor={popup} view={viewRef.current} close={close} notify={notify} doc={doc} />
        ) : (
          <EditorMenu
            anchor={popup}
            view={viewRef.current}
            doc={doc}
            project={project}
            type={type}
            source={source}
            actions={actions}
            ask={ask}
            search={search}
            picture={picture}
            notify={notify}
            close={close}
            open={setPopup}
          />
        ))}
    </>
  )
}
