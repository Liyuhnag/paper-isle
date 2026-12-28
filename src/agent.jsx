import { FileIcon } from './file-icon'
import { fileType } from './formats'
import {
  useMemo,
  useRef,
  useState,
  useImperativeHandle,
  useLayoutEffect,
  useEffect,
  useSyncExternalStore,
} from 'react'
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
  ArrowDown,
  Paperclip,
  Cloud,
  Eye,
  TextQuote,
  WandSparkles,
  PenLine,
  X,
  AtSign,
  SquareTerminal,
  Square,
  ShieldCheck,
  Settings2,
  FolderOpen,
  RefreshCw,
  Asterisk,
  MessageSquare,
  MapPin,
  ChevronRight,
  SquareCheckBig,
  Code2,
} from 'lucide-react'
import { Menu } from './controls'
import { Codex, Plane } from './art'
import { DemoReply, exampleReply } from './agent-demo'
import { agentRequest, pin, unpin, targetContext } from './context'
import { actionPrompt } from './ai-commands'
import { desktop, dirty } from './desktop'
import { editMode, provider } from './agent-chat'
import { AgentModelControls, PermissionMenu, permissions, effortName } from './agent-options'
import { resolveLink } from './targets'
import { followLink } from './document-actions'
import { LocalReply } from './agent-local'

const demoAgents = ['Codex', 'Claude Code', 'OpenCode']
function AgentIcon({ name }) {
  if (name === 'Codex') return <Codex />
  if (name === 'Claude Code') return <Asterisk className="claude-icon" size={17} />
  return <SquareTerminal size={16} />
}

function CopyReply({ reply, notify }) {
  const [copied, setCopied] = useState(false)
  useEffect(() => {
    if (!copied) return
    const timer = setTimeout(() => setCopied(false), 1600)
    return () => clearTimeout(timer)
  }, [copied])
  return (
    <button
      className="ico copy-reply"
      title="复制回复"
      aria-label={copied ? '已复制' : '复制回复'}
      onClick={async () => {
        try {
          await navigator.clipboard.writeText(reply)
          setCopied(true)
        } catch {
          notify('无法复制回复')
        }
      }}
    >
      {copied ? <Check /> : <Copy />}
    </button>
  )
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
function PromptPreview({ prompt, onClose, model, followUp, permission, project }) {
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
      {desktop && (
        <p className="agent-disclosure">
          {model}{' '}
          {permission === 'review'
            ? '在临时目录运行，不能直接读写当前项目。'
            : '在「' + project + '」根目录运行，可自行读取文件。' + permissions[permission][1]}
          {followUp && '本次会沿用已有对话。'}
          CLI 可能保存记录并调用云端模型。以下是纸屿本次发送的完整提示词。
        </p>
      )}
      <div ref={body}>
        {prompt
          .split(/(【(?:光标|插入点|选区开始|选区结束|段落开始|段落结束)】)/)
          .map((part, i) => (i % 2 ? <mark key={i}>{part}</mark> : part))}
      </div>
    </div>
  )
}

export function Agent({
  ref,
  doc,
  selection,
  viewRef,
  onClose,
  files,
  trigger,
  promptOverrides,
  chat,
  visible,
  projectId,
  prefs,
  openSettings,
  save,
  visitFile,
  onNavigate,
  notify,
}) {
  const {
    question,
    session,
    archive,
    model: chosen,
    permission: access,
    mode,
    targetId,
    reference,
    ignored,
    busy,
  } = useSyncExternalStore(chat.subscribe, chat.snapshot)
  const [panel, setPanel] = useState('')
  const { programs, error: programError } = prefs
  const agents = desktop ? prefs.enabled : demoAgents
  const model = chosen ?? prefs.primary
  const permission = access ?? prefs.permission
  const direct = desktop && permission !== 'review'
  const needsSave = direct && dirty(doc)
  const choice = prefs.choices[model]
  const options = { model: choice?.model, effort: choice?.effort, permission }
  const [view, setView] = useState(null)
  const input = useRef(null)
  const messages = useRef(null)
  const following = useRef(true)
  const [away, setAway] = useState(false)
  function latest() {
    following.current = true
    setAway(false)
    const el = messages.current
    if (el) el.scrollTop = el.scrollHeight
  }
  // Grow the draft with its contents, including when a pane is resized.
  useLayoutEffect(() => {
    const field = input.current
    if (!field || !visible) return
    function fit() {
      field.style.height = 'auto'
      field.style.height = field.scrollHeight + 'px'
    }
    fit()
    const observer = new ResizeObserver(fit)
    observer.observe(field.parentElement)
    return () => observer.disconnect()
  }, [visible, question])
  const hasMessages = session.length > 0
  useLayoutEffect(() => {
    const el = messages.current
    if (!visible || !el) return
    const observer = new ResizeObserver(() => {
      if (following.current) el.scrollTop = el.scrollHeight
    })
    observer.observe(el)
    return () => observer.disconnect()
  }, [visible, hasMessages])
  useLayoutEffect(() => {
    setView(viewRef.current)
  }, [viewRef])
  useEffect(() => {
    if (desktop && visible) prefs.inspect()
  }, [visible])
  useLayoutEffect(() => {
    if (desktop && !busy && chosen && !agents.includes(chosen)) {
      if (session.length) chat.set({ session: [], archive: [session, ...archive] })
      chat.set({ model: null, permission: null })
    }
  }, [agents, chosen, busy])
  function choose(reset) {
    setPanel('')
    prefs.inspect(model, reset)
  }
  function changePermission(next) {
    if (busy) return
    if (session.length && (next === 'review') !== (permission === 'review')) {
      chat.set({ session: [], archive: [session, ...archive] })
    }
    chat.set({ permission: next })
    setPanel('')
  }
  const installed = programs?.[provider[model]]
  const target = useMemo(() => targetId && targetContext(view, targetId, doc), [view, targetId, doc])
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
    chat.set({ targetId: null })
  }
  function removeReference() {
    release()
    chat.set({ ignored: selection, reference: null, mode: 'ask' })
    setPanel('')
  }
  useLayoutEffect(() => {
    if (targetId && visible) input.current?.focus()
  }, [targetId])
  useLayoutEffect(() => {
    const el = messages.current
    if (visible && el && following.current) el.scrollTop = el.scrollHeight
  }, [session, visible])
  useImperativeHandle(ref, () => ({
    open(action, range, prompt) {
      setPanel('')
      chat.set({
        targetId: pin(viewRef.current, { ...range, action }),
        reference: undefined,
        ignored: null,
        question: prompt ?? actionPrompt(action, promptOverrides, range.from !== range.to),
        mode: editMode(action),
      })
    },
  }))
  function draft(q, action) {
    chat.set({ question: q, mode: editMode(action) })
    input.current.focus()
  }
  const editable = !!(target || selected || context === doc)
  const currentMode = editable ? mode : 'ask'
  function request() {
    if (!direct)
      return agentRequest(question, target, refText, selected ? doc : context, desktop && currentMode)
    const location = target
      ? [
          '文件「' + doc.path + '」，' + target.label + '。',
          target.before +
            (target.text ? '【选区开始】' + target.text + '【选区结束】' : '【插入点】') +
            target.after,
        ].join('\n')
      : selected
        ? '文件「' + doc.path + '」中的选区\n' + refText
        : context
          ? '引用文件「' + context.path + '」。'
          : ''
    return {
      prompt: [
        '你正在项目根目录工作。用户要求修改时，请直接编辑磁盘上的文件并简述改动。仅提问时只回答问题。定位标记不属于正文。',
        location,
        question.trim(),
      ]
        .filter(Boolean)
        .join('\n\n'),
    }
  }
  const invalid = (!!targetId && !target) || !agents.includes(model) || (direct && !!doc.conflict)
  function submit(saveFirst = false) {
    if (!question.trim() || invalid || busy || (needsSave && !saveFirst)) return
    const data = request()
    const item = {
      q: question,
      model,
      source: data.source,
      context: target,
      append: data.append,
      prompt: data.prompt,
      citation: target
        ? target.kind + ' · ' + target.label
        : selected
          ? '所选文字 · ' + refText.length + ' 字'
          : context?.path,
    }
    latest()
    setPanel('')
    if (desktop) {
      const edit = !direct && currentMode !== 'ask'
      let anchor = targetId
      if (edit && !anchor && selected) {
        anchor = pin(viewRef.current, { ...selection, point: selection.from })
        chat.set({ targetId: anchor })
      }
      if (direct && targetId) release()
      chat.run(
        { ...item, options, edit, anchor, path: doc.path, original: edit ? (target?.text ?? refText) : '' },
        false,
        needsSave ? save : null,
      )
    } else {
      chat.set({
        question: '',
        session: [
          ...session,
          {
            ...item,
            reply: exampleReply(data),
            selected: !targetId && selected ? selection : null,
            captured: target ? target.text : refText,
          },
        ],
      })
    }
  }
  function newChat(next = []) {
    if (busy) return
    release()
    latest()
    const remaining = archive.filter((s) => s !== next)
    chat.set({
      archive: session.length ? [session, ...remaining] : remaining,
      session: next,
      question: '',
      reference: undefined,
      mode: 'ask',
      model: next[0]?.model ?? (desktop && session.length ? null : chosen),
      permission:
        next.at(-1)?.options?.permission === 'full'
          ? 'supervised'
          : (next.at(-1)?.options?.permission ?? null),
    })
    setPanel('')
  }
  function changeModel(next) {
    if (desktop && next !== model && session.length) {
      chat.set({ session: [], archive: [session, ...archive] })
    }
    chat.set({ model: next, ...(next !== model && permission === 'full' && { permission: null }) })
    setPanel('')
  }
  function attach(file) {
    release()
    chat.set({ reference: file.id, ignored: selection })
    setPanel('')
    draft(question.replace(/@$/, ''))
  }
  return (
    <aside className="assistant" aria-label={desktop ? '本机 Agent' : 'Agent 演示'}>
      <header className="topline agent-top">
        {model ? (
          <button
            className="model"
            title="选择本地 Agent"
            disabled={busy}
            aria-haspopup="menu"
            aria-expanded={panel === 'model'}
            onClick={() => setPanel(panel === 'model' ? '' : 'model')}
          >
            <span className="agent-mark" data-agent={provider[model]}>
              <AgentIcon name={model} />
            </span>
            <span className="agent-name">{model}</span>
            <ChevronDown size={13} />
          </button>
        ) : (
          <b>Agent</b>
        )}
        {desktop ? (
          <button
            className="agent-permission"
            data-permission={permission}
            title="权限模式"
            disabled={busy}
            aria-haspopup="menu"
            aria-expanded={panel === 'permission'}
            onClick={() => setPanel('permission')}
          >
            <ShieldCheck size={13} />
            <span>{permissions[permission][0]}</span>
            <ChevronDown size={12} />
          </button>
        ) : (
          <span className="demo-tag">演示</span>
        )}
        <div className="fill" />
        <button className="ico" title="新对话" disabled={busy} onClick={() => newChat()}>
          <Plus />
        </button>
        <button
          className="ico"
          title="对话历史"
          disabled={busy}
          aria-haspopup="menu"
          aria-expanded={panel === 'history'}
          onClick={() => setPanel(panel === 'history' ? '' : 'history')}
        >
          <History />
        </button>
        <span className="agent-top-rule" />
        <button className="ico" title="收起 Agent" onClick={onClose}>
          <PanelRightClose />
        </button>
      </header>
      {panel === 'model' && (
        <Menu className="model-list" label="本地 Agent" close={() => setPanel('')}>
          <b className="menu-label">本地 Agent {!desktop && <span className="demo-tag">演示</span>}</b>
          {agents.map((m) => (
            <button
              key={m}
              role="menuitemradio"
              aria-checked={model === m}
              title={programs?.[provider[m]]?.path}
              onClick={() => changeModel(m)}
            >
              <AgentIcon name={m} />
              {m}
              {desktop && programs && <small>{programs[provider[m]].available ? '已安装' : '未找到'}</small>}
              {model === m && <Check className="tick" size={16} />}
            </button>
          ))}
          {desktop && (
            <>
              <div className="agent-program">{installed?.path || '未检测到程序'}</div>
              <button role="menuitem" onClick={() => choose(false)}>
                <FolderOpen size={15} />
                选择 {model} 程序…
              </button>
              {installed?.custom && (
                <button role="menuitem" onClick={() => choose(true)}>
                  <RefreshCw size={15} />
                  恢复自动检测
                </button>
              )}
              <button
                role="menuitem"
                onClick={() => {
                  setPanel('')
                  openSettings()
                }}
              >
                <Settings2 size={15} />
                Agent 接入设置
              </button>
              {!!session.length && <div className="agent-program">切换助手将开启新对话</div>}
            </>
          )}
        </Menu>
      )}
      {panel === 'permission' && (
        <PermissionMenu value={permission} select={changePermission} close={() => setPanel('')} />
      )}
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
              disabled={!agents.includes(a[0].model)}
              onClick={() => newChat(a)}
            >
              <MessageSquare size={15} />
              <span>
                {desktop && a[0].model + ' · '}
                {a[0].q}
              </span>
            </button>
          ))}
        </Menu>
      )}
      {panel && <div className="dismiss" onClick={() => setPanel('')} />}
      {!agents.length && !busy ? (
        <div className="agent-welcome">
          <div className="welcome-inner">
            <Plane />
            <h2>还没有启用助手</h2>
            <button className="enable-agents" onClick={openSettings}>
              <Settings2 size={15} />
              前往设置选择 Agent
            </button>
          </div>
        </div>
      ) : !session.length ? (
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
                      action,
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
        <div
          className="messages"
          ref={messages}
          onClick={(event) => {
            const link = event.target.closest('a[data-href]')
            if (!link) return
            event.preventDefault()
            followLink(resolveLink(link, { files }, doc), notify, onNavigate)
          }}
          onScroll={(e) => {
            const el = e.currentTarget
            following.current = el.scrollHeight - el.scrollTop - el.clientHeight < 36
            setAway(!following.current)
          }}
        >
          {session.map((item, i) => (
            <section key={item.job ?? i}>
              <p className="question">{item.q}</p>
              {(desktop || item.context) && (
                <details className="sent-context">
                  <summary title="查看发送内容">
                    <Paperclip size={12} />
                    <span>{item.citation || '查看发送内容'}</span>
                    <ChevronDown size={12} />
                  </summary>
                  <div>{item.prompt}</div>
                </details>
              )}
              <div className="sender">
                <span className="agent-mark" data-agent={provider[item.model]}>
                  <AgentIcon name={item.model} />
                </span>
                <strong>{item.model}</strong>
                {desktop ? (
                  <small title={permissions[item.options.permission][0]}>
                    {[
                      item.options.model,
                      item.options.effort && effortName(item.options.effort),
                      item.options.permission !== permission && permissions[item.options.permission][0],
                    ]
                      .filter(Boolean)
                      .join(' · ')}
                  </small>
                ) : (
                  <small>示例回复</small>
                )}
                {item.reply && <CopyReply reply={item.reply} notify={notify} />}
              </div>
              {desktop ? (
                <LocalReply
                  item={item}
                  chat={chat}
                  doc={doc}
                  viewRef={viewRef}
                  projectId={projectId}
                  last={
                    i === session.length - 1 &&
                    !busy &&
                    !needsSave &&
                    !invalid &&
                    permission === item.options.permission
                  }
                  visitFile={visitFile}
                  files={files}
                  clear={(anchor) => {
                    if (anchor && anchor === chat.snapshot().targetId) removeReference()
                  }}
                />
              ) : (
                <DemoReply
                  item={item}
                  chat={chat}
                  viewRef={viewRef}
                  doc={doc}
                  removeReference={removeReference}
                />
              )}
            </section>
          ))}
        </div>
      )}
      <div className="agent-dock" hidden={!agents.length && !busy}>
        {away && hasMessages && (
          <button title="回到最新回复" className="jump-reply" onClick={latest}>
            <ArrowDown size={15} />
          </button>
        )}
        {direct && (
          <div className="agent-root" data-permission={permission} title={permissions[permission][1]}>
            <FolderOpen size={13} />
            <span>{doc.project}</span>
            <small>{permission === 'full' ? '可操作项目外文件和运行命令' : '项目根目录'}</small>
          </div>
        )}
        {(programError || (installed && !installed.available)) && (
          <button className="agent-missing" onClick={() => choose(false)}>
            {programError || '未找到 ' + model + '，选择程序'}
          </button>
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
          {panel === 'target' && (!targetId || target) && (
            <PromptPreview
              model={model}
              followUp={session.length > 0}
              permission={permission}
              project={doc.project}
              prompt={request().prompt}
              onClose={() => setPanel('')}
            />
          )}
          <div className="compose-references">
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
                <div className="context">
                  <button title="预览引用" onClick={() => setPanel('target')}>
                    {selected ? <TextQuote /> : <FileIcon filename={context?.filename || doc.filename} />}
                    <span>{selected ? '所选文字' : context.path}</span>
                    {(selected || desktop) && (
                      <small>{selected ? refText.length + ' 字' : direct ? '路径' : '全文'}</small>
                    )}
                  </button>
                  <button title="移除引用" onClick={removeReference}>
                    <X />
                  </button>
                </div>
              )
            )}
            <button
              className="ico attach-note"
              title="引用笔记"
              aria-haspopup="menu"
              aria-expanded={panel === 'ref'}
              onClick={() => setPanel(panel === 'ref' ? '' : 'ref')}
            >
              <AtSign />
            </button>
          </div>
          <textarea
            ref={input}
            rows="2"
            value={question}
            onChange={(e) => {
              chat.set({ question: e.target.value })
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
            {desktop && !direct && editable && (
              <label className="agent-mode" title="回复方式">
                <select
                  aria-label="回复方式"
                  value={currentMode}
                  onChange={(e) => chat.set({ mode: e.target.value })}
                >
                  <option value="ask">提问</option>
                  <option value="replace">改写</option>
                  <option value="append">续写</option>
                </select>
                <ChevronDown size={12} />
              </label>
            )}
            {desktop && model && (
              <AgentModelControls name={model} prefs={prefs} busy={busy} panel={panel} setPanel={setPanel} />
            )}
            <div className="fill" />
            {busy ? (
              <button
                className="send"
                aria-label="停止回复"
                title="停止回复"
                disabled={session.at(-1)?.status !== 'running'}
                onClick={() => chat.stop()}
              >
                <Square size={13} fill="currentColor" />
              </button>
            ) : (
              <button
                className={needsSave ? 'send save-agent' : 'send'}
                disabled={invalid || (desktop && !question.trim())}
                aria-label={desktop ? (needsSave ? '保存并发送给 ' : '发送给 ') + model : '发送演示消息'}
                onClick={() => (question.trim() ? submit(true) : input.current.focus())}
              >
                {needsSave ? '保存并发送' : <ArrowUp size={19} strokeWidth={2.2} />}
              </button>
            )}
          </div>
        </div>
        {desktop && (
          <div className="agent-scope">
            <span>
              <Cloud size={13} />
              可能调用云端模型
            </span>
            <button
              title="查看发送内容与权限"
              onClick={() => setPanel('target')}
              disabled={!!targetId && !target}
            >
              <Eye size={13} />
              预览发送内容
            </button>
          </div>
        )}
      </div>
    </aside>
  )
}
