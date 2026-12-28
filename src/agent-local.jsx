import { useState } from 'react'
import { Check, RotateCcw, SquarePen } from 'lucide-react'
import { AgentMarkdown } from './agent-markdown'
import { desktop } from './desktop'
import { resolveTarget } from './context'
import { insertText } from './editor'

function suggestionRange(item, view) {
  if (!view || !item.edit) return
  const text = view.state.doc
  const range = item.anchor ? resolveTarget(view, item.anchor) : { from: 0, to: text.length }
  if (!range || text.sliceString(range.from, range.to) !== item.original) return
  return item.append ? { from: range.to, to: range.to } : range
}

export function LocalReply({ item, chat, doc, projectId, viewRef, clear, last, visitFile, files }) {
  const [checking, setChecking] = useState(false)
  const [error, setError] = useState('')
  const { reply, status, edit, job } = item
  const show = (text) => (item.source && edit ? <p>{text}</p> : <AgentMarkdown text={text} />)
  const complete = status === 'done'
  const valid =
    complete &&
    edit &&
    !item.applied &&
    !item.discarded &&
    item.path === doc.path &&
    (item.anchor ? !!suggestionRange(item, viewRef.current) : item.original === doc.text)
  async function accept() {
    const view = viewRef.current
    setChecking(true)
    try {
      await desktop.edit(projectId, doc.path, { kind: 'verify', version: doc.version })
      if (view !== viewRef.current || !chat.snapshot().session.includes(item)) return
      const range = suggestionRange(item, view)
      if (!range) return
      clear(item.anchor)
      insertText(view, reply, range)
      chat.patch(job, { applied: true })
    } catch (e) {
      setError(String(e))
    } finally {
      setChecking(false)
    }
  }
  return (
    <>
      {edit && complete && !item.discarded ? (
        <div className="agent-revision">
          {!item.append && item.original && (
            <div className="revision-before">
              <b>原文</b>
              {show(item.original)}
            </div>
          )}
          <div className="revision-after">
            <b>{item.append ? '续写' : '建议'}</b>
            {show(reply)}
          </div>
        </div>
      ) : reply ? (
        show(reply)
      ) : null}
      {item.approval && (
        <div className="agent-approval" role="group" aria-label="操作授权">
          <strong>{item.approval.title}</strong>
          <pre>{item.approval.detail}</pre>
          <div className="reply-actions">
            <button className="accept-revision" onClick={() => chat.answer(item, true)}>
              允许一次
            </button>
            <button onClick={() => chat.answer(item, false)}>拒绝</button>
          </div>
        </div>
      )}
      {item.changes && (
        <div className="agent-changes">
          {item.changes.length ? (
            item.changes.map(({ path, kind }) => (
              <button
                key={path}
                title={path}
                disabled={kind === '删除' || !files.some((file) => file.path === path)}
                onClick={() => visitFile(path)}
              >
                <b>{kind}</b>
                <span>{path}</span>
              </button>
            ))
          ) : (
            <span>未检测到文稿变化</span>
          )}
        </div>
      )}
      {item.refreshError && (
        <p className="agent-error" role="alert">
          {item.refreshError}
        </p>
      )}
      {status === 'saving' && <p role="status">正在保存文稿…</p>}
      {!item.approval && (status === 'running' || status === 'stopping') && (
        <div role="status" className="agent-progress">
          <i />
          {status === 'stopping' ? '正在停止' : reply ? '正在回复' : '等待回复'}
        </div>
      )}
      {(error || item.error) && (
        <p role="status" className="agent-error">
          {error || item.error}
        </p>
      )}
      <div className="reply-actions">
        {edit &&
          complete &&
          (item.applied ? (
            <span>已采纳到草稿</span>
          ) : item.discarded ? (
            <span>已放弃</span>
          ) : valid && !error ? (
            <>
              <button className="accept-revision" disabled={checking} onClick={accept}>
                <Check />
                {item.append || !item.original ? '采纳并插入' : '采纳并替换'}
              </button>
              <button disabled={checking} onClick={() => chat.patch(job, { discarded: true })}>
                放弃
              </button>
            </>
          ) : (
            <span>原位置已变化，请重新引用</span>
          ))}
        {(status === 'failed' || status === 'stopped') && (
          <>
            {last && (
              <button title="使用原提示词和引用重试" onClick={() => chat.run(item, true)}>
                <RotateCcw />
                重试
              </button>
            )}
            <button disabled={!!chat.snapshot().question} onClick={() => chat.set({ question: item.q })}>
              <SquarePen />
              重新编辑
            </button>
          </>
        )}
      </div>
    </>
  )
}
