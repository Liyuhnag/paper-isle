import { FileIcon } from './file-icon'
import { fileType } from './formats'
import { useRef, useState, useImperativeHandle, useLayoutEffect } from 'react'
import {
  ArrowUp,
  ArrowUpRight,
  Check,
  ChevronDown,
  Copy,
  History,
  ListFilter,
  PanelRightClose,
  Plus,
  Sparkles,
  TextQuote,
  WandSparkles,
  PenLine,
  X,
  AtSign,
  SquareTerminal,
  Asterisk,
  MessageSquare,
  MapPin,
  ChevronRight,
  SquareCheckBig,
  Code2,
} from 'lucide-react'
import { Menu } from './controls'
import { Codex, Plane } from './art'
import { insertText } from './editor'
import { agentRequest, pin, unpin, resolveTarget, targetContext } from './context'
import { actionPrompt } from './ai-commands'

const agents = ['Codex', 'Claude Code', 'OpenCode']
function AgentIcon({ name }) {
  if (name === 'Codex') return <Codex />
  if (name === 'Claude Code') return <Asterisk className="claude-icon" size={17} />
  return <SquareTerminal size={16} />
}

const writingPrompts = [
  [ListFilter, '总结这篇笔记', 'summary'],
  [WandSparkles, '润色文字', 'polish'],
  [PenLine, '继续写作', 'continue'],
]

const sourcePrompts = [
  [ListFilter, '解释文件结构', 'explain'],
  [SquareCheckBig, '检查格式', 'check'],
  [Code2, '补全内容', 'complete'],
]
function exampleReply({ body: text, question, context, source }) {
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

function PromptPreview({ prompt, onClose }) {
  const body = useRef(null)
  const [copied, setCopied] = useState(false)
  useLayoutEffect(() => {
    const el = body.current
    const marker = el.querySelector('mark')
    if (marker) el.scrollTop = marker.offsetTop - el.clientHeight * 0.45
  }, [prompt])
  return (
    <div className="popover target-preview">
      <header>
        发送内容预览
        <span className="fill" />
        <button
          title={copied ? '已复制' : '复制完整提示词'}
          onClick={async () => {
            try {
              await navigator.clipboard.writeText(prompt)
              setCopied(true)
            } catch {
              const range = document.createRange()
              range.selectNodeContents(body.current)
              window.getSelection().removeAllRanges()
              window.getSelection().addRange(range)
            }
          }}
        >
          {copied ? <Check /> : <Copy />}
        </button>
        <button title="关闭预览" onClick={onClose}>
          <X />
        </button>
      </header>
      <div ref={body}>
        {prompt
          .split(/(【(?:光标|插入点|选区开始|选区结束|段落开始|段落结束)】)/)
          .map((part, i) => (i % 2 ? <mark key={i}>{part}</mark> : part))}
      </div>
    </div>
  )
}

export function Agent({ ref, doc, selection, viewRef, onClose, files, trigger, promptOverrides }) {
  const [question, setQuestion] = useState('')
  const [session, setSession] = useState([])
  const [archive, setArchive] = useState([])
  const [panel, setPanel] = useState('')
  const [model, setModel] = useState('Codex')
  const [reference, setReference] = useState(undefined)
  const [copied, setCopied] = useState(-1)
  const [ignored, setIgnored] = useState(null)
  const input = useRef(null)
  const [targetId, setTargetId] = useState(null)
  const target = targetId && targetContext(viewRef.current, targetId, doc)
  const selected = targetId ? !!target?.text : selection.from !== selection.to && ignored !== selection
  const context =
    reference === undefined ? doc : reference === null ? null : files.find((file) => file.id === reference)
  const structured = fileType(selected || !context ? doc.filename : context.filename) !== 'markdown'
  const prompts = structured ? sourcePrompts : writingPrompts
  const refText = targetId
    ? doc.text
    : selected
      ? doc.text.slice(selection.from, selection.to)
      : context?.text || ''
  function release() {
    if (targetId) unpin(viewRef.current)
    setTargetId(null)
  }
  function removeReference() {
    release()
    setIgnored(selection)
    setReference(null)
    setPanel('')
  }
  function applySuggestion(item) {
    const range = resolveTarget(viewRef.current, item.context.id)
    if (!range) return
    if (targetId === item.context.id) removeReference()
    insertText(viewRef.current, item.reply, item.append ? { from: range.to, to: range.to } : range)
    setSession((list) => list.map((entry) => (entry === item ? { ...entry, applied: true } : entry)))
  }
  // Focus as the panel opens, before a subsequent file-tree action can take focus.
  useLayoutEffect(() => {
    if (targetId) input.current?.focus()
  }, [targetId])
  useImperativeHandle(ref, () => ({
    open(action, range, prompt) {
      setTargetId(pin(viewRef.current, { ...range, action }))
      setPanel('')
      setReference(undefined)
      setIgnored(null)
      const hasSelection = range.from !== range.to
      setQuestion(prompt ?? actionPrompt(action, promptOverrides, hasSelection))
    },
  }))
  function draft(q) {
    setQuestion(q)
    input.current.focus()
  }
  function submit() {
    if (!question.trim() || (targetId && !target)) return
    const request = agentRequest(question, target, refText, selected ? doc : context)
    const reply = exampleReply(request)
    setSession((list) => [
      ...list,
      {
        q: question,
        model,
        reply,
        source: request.source,
        context: target,
        append: request.append,
        prompt: request.prompt,
        selected: !targetId && selected ? selection : null,
        captured: target ? target.text : refText,
      },
    ])
    setQuestion('')
    setPanel('')
    requestAnimationFrame(() => {
      const c = document.querySelector('.messages')
      if (c) c.scrollTop = c.scrollHeight
    })
  }
  function newChat() {
    release()
    if (session.length) setArchive((items) => [session, ...items])
    setSession([])
    setQuestion('')
    setPanel('')
    setReference(undefined)
  }
  function attach(file) {
    release()
    setReference(file.id)
    setIgnored(selection)
    setPanel('')
    draft(question.replace(/@$/, ''))
  }
  return (
    <aside className="assistant" aria-label="Agent 演示">
      <header className="topline agent-top">
        <Sparkles className="purple" size={19} strokeWidth={2} />
        <b>Agent</b>
        <span className="demo-tag">演示</span>
        <div className="fill" />
        <button className="ico" title="新对话" onClick={newChat}>
          <Plus />
        </button>
        <button
          className="ico"
          title="对话历史"
          aria-haspopup="menu"
          aria-expanded={panel === 'history'}
          onClick={() => setPanel(panel === 'history' ? '' : 'history')}
        >
          <History />
        </button>
        <button className="ico" title="收起 Agent" onClick={onClose}>
          <PanelRightClose />
        </button>
      </header>
      {panel === 'history' && (
        <Menu className="history" label="对话历史" close={() => setPanel('')}>
          <b className="menu-label">对话历史</b>
          {!archive.length && !session.length && <div className="no-results">当前文件还没有对话</div>}
          {!!session.length && (
            <button role="menuitemradio" aria-checked="true" onClick={() => setPanel('')}>
              <MessageSquare size={15} />
              <span>{session[0].q}</span>
              <Check className="tick" size={16} />
            </button>
          )}
          {archive.map((a, i) => (
            <button
              key={i}
              role="menuitemradio"
              aria-checked="false"
              onClick={() => {
                setArchive([...archive.filter((s) => s !== a), ...(session.length ? [session] : [])])
                release()
                setSession(a)
                setPanel('')
              }}
            >
              <MessageSquare size={15} />
              <span>{a[0].q}</span>
            </button>
          ))}
        </Menu>
      )}
      {panel && <div className="dismiss" onClick={() => setPanel('')} />}
      {!session.length ? (
        <div className="agent-welcome">
          <div className="welcome-inner">
            <Plane />
            <h2>有什么可以帮你？</h2>
            <div className="prompts">
              {prompts.map(([Icon, label, action], i) => (
                <button
                  key={label}
                  onClick={() =>
                    draft(
                      action === 'complete'
                        ? '请根据上下文补全这里的内容，保留原来的缩进。'
                        : actionPrompt(action, promptOverrides, selected),
                    )
                  }
                >
                  <Icon className="purple" size={17} />
                  {structured
                    ? label
                    : selected && i < 2
                      ? ['总结所选内容', '润色所选文字'][i]
                      : target && i === 2
                        ? '从这里续写'
                        : label}
                  <ArrowUpRight size={15} />
                </button>
              ))}
            </div>
          </div>
        </div>
      ) : (
        <div className="messages">
          {session.map((item, i) => (
            <section key={i}>
              {item.context && (
                <details className="sent-context">
                  <summary>
                    <MapPin size={13} />
                    {item.context.kind} · {item.context.label}
                  </summary>
                  <div>{item.prompt}</div>
                </details>
              )}
              <p className="question">{item.q}</p>
              <div className="sender">
                <Sparkles className="purple" size={16} />
                {item.model} · 示例回复
              </div>
              <p>
                {item.reply ||
                  (item.source
                    ? '当前是交互演示，尚未连接本地 Agent。'
                    : '当前是交互演示，尚未连接本地 Agent。可以用「山野漫游计划」试试总结、润色或续写。')}
              </p>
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
                  {item.selected &&
                    doc.text.slice(item.selected.from, item.selected.to) === item.captured && (
                      <button onClick={() => insertText(viewRef.current, item.reply, item.selected)}>
                        替换选区
                      </button>
                    )}
                  <button
                    title="复制回复"
                    onClick={async () => {
                      await navigator.clipboard.writeText(item.reply)
                      setCopied(i)
                    }}
                  >
                    {copied === i ? <Check /> : <Copy />}
                  </button>
                </div>
              )}
            </section>
          ))}
        </div>
      )}
      <div className="composer">
        {panel === 'ref' && (
          <Menu className="ref-list" label="引用笔记" close={() => setPanel('')}>
            <b className="menu-label">引用文件 · {doc.project}</b>
            {files.map((file) => (
              <button
                role="menuitemradio"
                aria-checked={!selected && !targetId && file === context}
                key={file.path}
                title={file.path}
                onClick={() => attach(file)}
              >
                <FileIcon filename={file.filename} />
                <span className="ref-label">
                  <strong>{file.filename}</strong>
                  <small>{file.folder || '根目录'}</small>
                </span>
                {!selected && !targetId && file === context && <Check className="tick" size={16} />}
              </button>
            ))}
          </Menu>
        )}
        {panel === 'model' && (
          <Menu className="model-list" label="本地 Agent" close={() => setPanel('')}>
            <b className="menu-label">
              本地 Agent <span className="demo-tag">演示</span>
            </b>
            {agents.map((m) => (
              <button
                key={m}
                role="menuitemradio"
                aria-checked={model === m}
                onClick={() => {
                  setModel(m)
                  setPanel('')
                }}
              >
                <AgentIcon name={m} />
                {m}
                {model === m && <Check className="tick" size={16} />}
              </button>
            ))}
          </Menu>
        )}
        {panel === 'target' && target && (
          <PromptPreview
            prompt={agentRequest(question, target, refText, selected ? doc : context).prompt}
            onClose={() => setPanel('')}
          />
        )}
        {targetId ? (
          <div className="pinned-context">
            <div className="pin-label">
              <MapPin size={14} />
              {target ? (
                <button title="查看发送内容" onClick={() => setPanel('target')}>
                  <span>{doc.filename}</span>
                  {target.label}
                  <ChevronRight size={12} />
                </button>
              ) : (
                <span>引用位置已改动，请在正文用 {trigger} 重新选择</span>
              )}
              <button title="移除引用" onClick={removeReference}>
                <X size={13} />
              </button>
            </div>
            {target && (
              <button className="pin-sample" onClick={() => setPanel('target')} title="查看发送内容">
                {target.text ? (
                  <span>{target.text}</span>
                ) : (
                  <>
                    <span>{target.before.slice(-10).replace(/^[，。！？、]+/, '')}</span>
                    <i />
                    <span>{target.after.slice(0, 10)}</span>
                    {!target.before && !target.after && '文稿开头'}
                  </>
                )}
              </button>
            )}
          </div>
        ) : (
          (selected || context) && (
            <button className="context" title="移除引用" onClick={removeReference}>
              {selected ? <TextQuote /> : <FileIcon filename={context?.filename || doc.filename} />}
              <span>{selected ? '所选文字 · ' + refText.length + ' 字' : context.path}</span>
              <X />
            </button>
          )
        )}
        <textarea
          ref={input}
          rows="2"
          value={question}
          onChange={(e) => {
            setQuestion(e.target.value)
            if (e.target.value.endsWith('@')) setPanel('ref')
          }}
          aria-label="发给 Agent 的消息"
          placeholder={
            target
              ? structured
                ? '想对这里的源码做什么？'
                : selected
                  ? '想怎么修改这段文字？'
                  : '想在这里写点什么？'
              : '输入消息，@ 引用文件…'
          }
          onKeyDown={(e) => {
            if (e.key === 'Enter' && !e.shiftKey && !e.nativeEvent.isComposing) {
              e.preventDefault()
              submit()
            }
            if (e.key === 'Escape') setPanel('')
          }}
        />
        <div className="compose-actions">
          <button
            className="model"
            title="选择本地 Agent"
            aria-haspopup="menu"
            aria-expanded={panel === 'model'}
            onClick={() => setPanel(panel === 'model' ? '' : 'model')}
          >
            <AgentIcon name={model} />
            {model}
            <ChevronDown size={13} />
          </button>
          <div className="fill" />
          <button
            className="ico"
            title="引用笔记"
            aria-haspopup="menu"
            aria-expanded={panel === 'ref'}
            onClick={() => setPanel(panel === 'ref' ? '' : 'ref')}
          >
            <AtSign />
          </button>
          <button
            className="send"
            disabled={!!targetId && !target}
            aria-label="发送演示消息"
            onClick={() => (question.trim() ? submit() : input.current.focus())}
          >
            <ArrowUp size={19} strokeWidth={2.2} />
          </button>
        </div>
      </div>
    </aside>
  )
}
