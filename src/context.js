import { StateEffect, StateField } from '@codemirror/state'
import { Decoration, EditorView, WidgetType } from '@codemirror/view'
import { fileType, formats } from './formats'
import { outline } from './structured'

const focusTarget = StateEffect.define()

class AgentCaret extends WidgetType {
  toDOM() {
    const el = document.createElement('span')
    el.className = 'agent-caret'
    el.title = 'Agent 插入位置'
    return el
  }
}

// Keep positions in the editor, outside the Markdown. A move of the user's
// selection has no effect on the location a particular reply belongs to.
function remap(target, changes) {
  const { from, to, point } = target
  let overwritten = false
  changes.iterChangedRanges((start, end) => {
    if (from === to ? start <= from && end >= from : start < to && end > from) overwritten = true
  })
  if (overwritten) return null
  return {
    ...target,
    from: changes.mapPos(from, 1),
    to: changes.mapPos(to, -1),
    point: changes.mapPos(point, point === to ? -1 : 1),
  }
}

export const agentTargets = StateField.define({
  create: () => ({ active: null, targets: new Map() }),
  update(previous, tr) {
    let { active, targets } = previous
    if (tr.docChanged && targets.size) {
      targets = new Map()
      for (const [key, range] of previous.targets) {
        const next = remap(range, tr.changes)
        if (next) targets.set(key, next)
      }
    }
    for (const effect of tr.effects) {
      if (!effect.is(focusTarget)) continue
      const { id, range } = effect.value
      active = id
      if (range) targets = new Map(targets).set(id, range)
    }
    return active === previous.active && targets === previous.targets ? previous : { active, targets }
  },
  provide: (field) =>
    EditorView.decorations.from(field, ({ active, targets }) => {
      const range = targets.get(active)
      if (!range) return Decoration.none
      const { from, to } = range
      return Decoration.set([
        from === to
          ? Decoration.widget({ widget: new AgentCaret(), side: 1 }).range(from)
          : Decoration.mark({ class: 'agent-highlight' }).range(from, to),
      ])
    }),
})

export function pin(view, range) {
  const id = Symbol()
  view.dispatch({ effects: focusTarget.of({ id, range }) })
  return id
}
export function unpin(view) {
  view.dispatch({ effects: focusTarget.of({ id: null }) })
}
export function resolveTarget(view, id) {
  return view?.state.field(agentTargets).targets.get(id)
}

export function targetContext(view, id, file) {
  const range = resolveTarget(view, id)
  if (!range) return null
  const doc = view.state.doc
  const { from, to, point, paragraph } = range
  const row = doc.lineAt(point)
  const column = point - row.from + 1
  const label = '第 ' + row.number + ' 行，第 ' + column + ' 列'
  const text = doc.sliceString(from, to)
  const before = doc.sliceString(Math.max(0, from - 240), from)
  const after = doc.sliceString(to, Math.min(doc.length, to + 240))
  const type = fileType(file.filename)
  const section = type === 'markdown' ? outline(doc.sliceString(0, point), type).at(-1)?.label : undefined
  const kind = paragraph ? '当前段落' : text ? '所选文字' : '插入位置'
  const marked = paragraph
    ? '【段落开始】' + text.slice(0, point - from) + '【光标】' + text.slice(point - from) + '【段落结束】'
    : text
      ? '【选区开始】' + text + '【选区结束】'
      : '【插入点】'
  const instruction = [
    '项目「' +
      file.project +
      '」中的文稿「' +
      file.path +
      '」' +
      (section ? '，所在章节为「' + section + '」' : '') +
      '。',
    '用户在 ' + formats[type].name + ' 源码的' + label + '调用了你。「这里」指下文标记的' + kind + '。',
    text
      ? '修改时只改标记范围内的文字，保留周围内容和格式。'
      : '续写或补充时只返回插入点所需的内容，避免重复前后文。',
    '位置标记仅作定位，不要写入回复。',
    '',
    before + marked + after,
  ].join('\n')
  return { id, kind, label, text, section, before, after, instruction, paragraph, action: range.action }
}

// Keep the prompt inspector and the actual request in sync.
export function agentRequest(question, context, reference, file, mode) {
  const type = fileType(file?.filename)
  const source = type && type !== 'markdown'
  const summary =
    ['summary', 'explain', 'check'].includes(context?.action) ||
    /总结|概括|摘要|提炼/.test(question) ||
    (source && /文件结构|检查.*格式/.test(question))
  const wholeNote = summary && context && !context.text
  const append = mode
    ? mode === 'append'
    : !!context?.text && (context.action === 'continue' || /续写|继续写|接着写|往下写/.test(question))
  const body = context ? context.text || (wholeNote ? reference : context.before + context.after) : reference
  const prompt = [
    question.trim(),
    !context && file ? '项目「' + file.project + '」中的文稿「' + file.path + '」。' : '',
    source ? '文件格式为 ' + formats[type].name + '。如需改动，保留缩进和原有结构，仅返回所需源码。' : '',
    mode === 'replace'
      ? '只返回可直接替换原文的内容，保留原有格式，不附解释或额外的代码围栏。'
      : append
        ? '请在指定位置或引用末尾续写，仅返回新增内容，保留原文，不附解释。'
        : '',
    context?.instruction,
    wholeNote
      ? (source ? '文件全文\n' : '用于总结的全文\n') + reference
      : !context && reference
        ? '引用内容\n' + reference
        : '',
  ]
    .filter(Boolean)
    .join('\n\n')
  return { question, context, body, prompt, append, source }
}
