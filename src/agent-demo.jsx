// Standalone HTML preview only. The desktop panel always uses the native bridge.
import { AgentMarkdown } from './agent-markdown'
import { insertText } from './editor'
import { resolveTarget } from './context'

export function exampleReply({ body: text, question, context, source }) {
  if (context && /哪里|哪一行|位置|指的是|在哪|何处/.test(question)) {
    return context.text
      ? '你指的是' + context.label + '的「' + context.text + '」。'
      : '你指的是' +
          context.label +
          '，' +
          (context.before ? '在「' + context.before.trimEnd().slice(-16) + '」之后。' : '位于文稿开头。')
  }
  if (source) return ''
  if (context && /续写|继续|补充/.test(question)) {
    if (context.before.includes('不打卡') && context.after.startsWith('沿着湖边')) return '只带上水壶和相机，'
    if (text.includes('木屋') || text.includes('山野')) return '风轻轻吹过，湖面泛起细小的波纹。'
    return '停下来想一想，还有哪些细节值得记下？'
  }
  if (context && /润色|改写|重写/.test(question) && !context.text) return ''

  const headings = [...text.matchAll(/^## (.+)$/gm)].map((m) => m[1])
  const first = text
    .split('\n')
    .find((line) => line && !/^(#|!|>|-)/.test(line))
    ?.replaceAll('**', '')
  if (/^(#* *)山野漫游计划$/.test(text) && /润色|改写/.test(question))
    return text.replace('山野漫游计划', '山野漫游 · 两天一夜')
  const mountain = text.includes('山野漫游计划') && text.includes('木屋')
  if (/总结|概括|摘要|提炼/.test(question)) {
    if (mountain)
      return '这是一趟两天一夜的山野之旅。第一天沿湖徒步，夜宿木屋，第二天清晨看雪山。木屋和地图已备好，出发前还要整理装备、给设备充电。'
    return (
      [first, headings.length ? '主要内容包括' + headings.join('、') + '。' : '']
        .filter(Boolean)
        .join('\n') || text.slice(0, 150)
    )
  }
  if (mountain && /续写|继续|补充/.test(question))
    return '回程前，想在湖边多坐一会儿。把松林的倒影、木屋升起的炊烟和远处那抹雪白，都留在这一页。'
  if (mountain && /润色|改写|重写/.test(question))
    return '这个周末，想把两天一夜留给山野。沿着湖边的小径慢慢走，看落日沉进松林，等清晨的第一束光轻轻落在雪山上。'
  if (/润色|改写/.test(question) && text.startsWith('这次想去山里住上'))
    return '想去山里住上 **两天一夜**。沿着湖畔的小径慢慢走，看暮色落进松林，再等清晨的第一束光照亮雪山。'
  if (/润色|改写|续写/.test(question) && text.length < 200 && text)
    return text
      .trim()
      .replaceAll('非常', '')
      .replaceAll('这次想', '这一次，我想')
      .replaceAll('，然后', '，再')
      .replace(/([^。！？，])$/, '$1。')
  return ''
}

export function DemoReply({ item, chat, viewRef, doc, removeReference }) {
  function applySuggestion(item) {
    const range = resolveTarget(viewRef.current, item.context.id)
    if (!range) return
    if (chat.snapshot().targetId === item.context.id) removeReference()
    insertText(viewRef.current, item.reply, item.append ? { from: range.to, to: range.to } : range)
    chat.set({
      session: chat.snapshot().session.map((entry) => (entry === item ? { ...entry, applied: true } : entry)),
    })
  }
  return (
    <>
      {item.reply ? (
        <AgentMarkdown text={item.reply} />
      ) : (
        <p>
          {item.source
            ? '当前是交互演示，尚未连接本地 Agent。'
            : '当前是交互演示，尚未连接本地 Agent。可以用「山野漫游计划」试试总结、润色或续写。'}
        </p>
      )}
      {item.reply && (
        <div className="reply-actions">
          {item.applied ? (
            <span>已应用</span>
          ) : item.context ? (
            resolveTarget(viewRef.current, item.context.id) ? (
              <button onClick={() => applySuggestion(item)}>
                {item.append
                  ? '在选区后插入'
                  : item.context.paragraph
                    ? '替换当前段落'
                    : item.context.text
                      ? '替换选区'
                      : '插入原位置'}
              </button>
            ) : (
              <span>原位置已变更</span>
            )
          ) : (
            <button
              onClick={() => {
                insertText(viewRef.current, '\n\n' + item.reply, {
                  from: doc.text.length,
                  to: doc.text.length,
                })
              }}
            >
              追加到文末
            </button>
          )}
          {item.selected && doc.text.slice(item.selected.from, item.selected.to) === item.captured && (
            <button onClick={() => insertText(viewRef.current, item.reply, item.selected)}>替换选区</button>
          )}
        </div>
      )}
    </>
  )
}
