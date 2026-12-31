import { useEffect, useRef, useState } from 'react'
import { Check, Copy, QrCode, Send, Smartphone } from 'lucide-react'
import { QRCodeSVG } from 'qrcode.react'
import { desktop } from './desktop'

export function PhoneSettings({ document }) {
  const [session, setSession] = useState(null)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [copied, setCopied] = useState('')
  const serial = useRef(0)
  const phase = session?.phase
  const code = session?.code
  useEffect(() => {
    if (busy || phase === 'off') return
    let timer
    const id = ++serial.current
    async function refresh() {
      try {
        const result = await desktop.phone({ action: 'status' })
        if (id !== serial.current) return
        setSession(result)
        timer = setTimeout(refresh, result.phase === 'paired' ? 4000 : 1000)
      } catch (e) {
        if (id === serial.current) setSession({ phase: 'off', message: String(e) })
      }
    }
    refresh()
    return () => {
      ++serial.current
      clearTimeout(timer)
    }
  }, [busy, phase])
  async function run(request) {
    ++serial.current
    setBusy(true)
    setError('')
    try {
      setSession(await desktop.phone(request))
    } catch (e) {
      setError(String(e))
    } finally {
      setBusy(false)
    }
  }
  async function copy() {
    try {
      await desktop.copyText(code)
      setCopied(code)
    } catch {
      setError('复制失败，请手动选择连接码。')
    }
  }
  const stop = () => run({ action: 'stop' })
  const seconds = session?.seconds || 0
  const countdown = Math.floor(seconds / 60) + ':' + String(seconds % 60).padStart(2, '0')
  return (
    <section className="phone-settings" aria-labelledby="settings-phone">
      <h2 id="settings-phone" tabIndex={-1}>
        连接 iPhone
      </h2>
      {phase === 'off' && (
        <>
          <p>在 iPhone 上阅读你选中的文稿。通过 Cloudflare 临时隧道连接，无需注册纸屿账号。</p>
          <button className="phone-primary" disabled={busy} onClick={() => run({ action: 'start' })}>
            <QrCode size={16} />
            生成连接码
          </button>
          {session.message && <p role="status">{session.message}</p>}
        </>
      )}
      {phase === 'starting' && (
        <div className="phone-actions">
          <span role="status">正在验证 Cloudflare 连接，可能需要一两分钟…</span>
          <button disabled={busy} onClick={stop}>
            取消连接
          </button>
        </div>
      )}
      {phase === 'invite' && (
        <div className="phone-invite">
          <QRCodeSVG value={code} size={164} marginSize={4} level="M" title="iPhone 连接二维码" />
          <div>
            <strong>用 iPhone 上的纸屿扫码</strong>
            <p>也可以直接输入或粘贴下方的完整连接码。</p>
            <code>{code}</code>
            <div className="phone-actions">
              <button onClick={copy}>
                {copied === code ? <Check size={15} /> : <Copy size={15} />}
                {copied === code ? '已复制' : '复制连接码'}
              </button>
              <span>{countdown} 后失效</span>
              <button disabled={busy} onClick={stop}>
                取消连接
              </button>
            </div>
          </div>
        </div>
      )}
      {phase === 'confirm' && (
        <>
          <p role="status">iPhone 请求配对。请确认手机上的四位数字与下方一致。</p>
          <div className="phone-actions">
            <b>{session.check}</b>
            <button
              className="phone-primary"
              disabled={busy}
              onClick={() => run({ action: 'approve', check: session.check })}
            >
              确认配对
            </button>
            <button disabled={busy} onClick={stop}>
              拒绝
            </button>
            <span>{countdown} 后失效</span>
          </div>
        </>
      )}
      {phase === 'paired' && (
        <>
          <div className="phone-actions">
            <Smartphone size={17} />
            <strong role="status">{session.online ? 'iPhone 已连接' : '已配对，等待 iPhone 上线'}</strong>
            <button disabled={busy} onClick={stop}>
              撤销配对
            </button>
          </div>
          {session.title && (
            <div className="phone-actions">
              <span>已分享《{session.title}》</span>
              <button disabled={busy} onClick={() => run({ action: 'share', draft: null })}>
                停止分享
              </button>
            </div>
          )}
          {document ? (
            <>
              <p>
                仅分享《{document.filename}》当前的 Markdown 文本，包含未保存的修改。再次分享会替换上一份。
              </p>
              <button
                className="phone-primary"
                disabled={busy}
                onClick={() =>
                  run({ action: 'share', draft: { title: document.filename, text: document.text } })
                }
              >
                <Send size={15} />
                分享当前文稿
              </button>
            </>
          ) : (
            <p>打开一篇 Markdown 文稿后，回到这里分享只读副本。</p>
          )}
          <p>内容经 Cloudflare 转发。退出桌面端会断开连接，手机已下载的副本可离线阅读。</p>
        </>
      )}
      {error && <p role="alert">{error}</p>}
    </section>
  )
}
