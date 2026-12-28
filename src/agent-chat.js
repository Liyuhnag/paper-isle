import { desktop } from './desktop'

export const provider = { Codex: 'codex', 'Claude Code': 'claude' }

export function editMode(action) {
  if (action === 'polish') return 'replace'
  if (action === 'continue' || action === 'complete') return 'append'
  return 'ask'
}

// A desktop chat belongs to the open project and stable note id. Only the
// visible panel subscribes. A background turn never holds a CodeMirror view.
export function agentChat({ agentChats, nativeId }, noteId, refreshProject) {
  const existing = agentChats?.get(noteId)
  if (existing) return existing
  const listeners = new Set()
  let state = {
    question: '',
    session: [],
    archive: [],
    model: desktop ? null : 'Codex',
    permission: null,
    mode: 'ask',
    targetId: null,
    reference: undefined,
    ignored: null,
    busy: false,
  }
  const chat = {
    snapshot: () => state,
    subscribe(listener) {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
    set(changes) {
      state = { ...state, ...changes }
      for (const listener of listeners) listener()
    },
    patch(job, changes) {
      chat.set({ session: state.session.map((item) => (item.job === job ? { ...item, ...changes } : item)) })
    },
    async answer(item, allow) {
      const id = item.approval.id
      chat.patch(item.job, { approval: null })
      try {
        await desktop.answerAgent(item.job, id, allow)
      } catch (e) {
        if (state.busy && state.session.at(-1)?.job === item.job) chat.patch(item.job, { error: String(e) })
      }
    },
    async run(item, retry = false, save) {
      if (state.busy) return
      const job = crypto.randomUUID()
      const conversation = state.session[0]?.conversation ?? crypto.randomUUID()
      const entry = {
        ...item,
        job,
        conversation,
        status: save ? 'saving' : 'running',
        reply: '',
        error: '',
        changes: null,
        approval: null,
        refreshError: '',
      }
      const previous = retry ? state.session.slice(0, -1) : state.session
      chat.set({
        session: [...previous, entry],
        question: retry ? state.question : '',
        model: item.model,
        permission: item.options.permission,
        busy: true,
      })
      let flushTimer
      let partial = ''
      let done = false
      let sent = false
      try {
        if (save) {
          await save()
          chat.patch(job, { status: 'running' })
        }
        sent = true
        const result = await desktop.runAgent(
          {
            project: nativeId,
            provider: provider[item.model],
            job,
            conversation,
            prompt: item.prompt,
            options: item.options,
          },
          (delta) => {
            if (done) return
            if (delta === null) {
              // Retry an early stop once the host has registered the process.
              if (state.session.at(-1)?.status === 'stopping') desktop.stopAgent(job).catch(() => {})
              return
            }
            if (delta.approval) {
              chat.patch(job, { approval: delta.approval })
              return
            }
            partial = delta ? partial + delta : ''
            // Batch Markdown parsing. WebKit may suspend animation frames
            // entirely while the window is covered, even during a live turn.
            flushTimer ??= setTimeout(() => {
              flushTimer = undefined
              chat.patch(job, { reply: partial })
            }, 32)
          },
        )
        chat.patch(job, { reply: result.replace(/\r\n?/g, '\n'), status: 'done' })
      } catch (e) {
        const error = String(e)
        chat.patch(job, { reply: partial, status: error === '已停止' ? 'stopped' : 'failed', error })
      } finally {
        done = true
        clearTimeout(flushTimer)
        chat.patch(job, { approval: null })
        if (sent && item.options.permission !== 'review') {
          try {
            const changes = await refreshProject(nativeId)
            chat.patch(job, { changes })
          } catch (e) {
            chat.patch(job, { refreshError: '无法刷新磁盘内容。' + String(e) })
          }
        }
        chat.set({ busy: false })
      }
    },
    async stop() {
      const last = state.session.at(-1)
      if (last?.status !== 'running') return
      chat.patch(last.job, { status: 'stopping' })
      try {
        await desktop.stopAgent(last.job)
      } catch {
        if (state.busy) chat.patch(last.job, { status: 'running', error: '停止失败，请重试。' })
      }
    },
  }
  agentChats?.set(noteId, chat)
  return chat
}
