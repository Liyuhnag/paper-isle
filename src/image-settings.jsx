import { useRef, useState } from 'react'
import {
  Check,
  ChevronDown,
  Cloud,
  Folder,
  KeyRound,
  ArrowRight,
  PlugZap,
  LoaderCircle,
  CircleCheck,
  CircleAlert,
} from 'lucide-react'
import { Menu } from './controls'
import { defaults, providers, providerFor, validateConnection, validateStorage } from './image-preferences'
import { imageLink } from './project-images'

const emptyKeys = { access: '', secret: '' }
const connectionErrors = {
  credentials: '请填写完整的访问密钥。',
  denied: '存储桶拒绝访问，请检查密钥和读取权限。',
  missing: '未找到存储桶，请确认名称和地域。',
  endpoint: '请确认服务端点和存储桶所在的地域。',
  timeout: '连接超时，请检查网络后重试。',
  unreachable: '无法连接，请检查网络和服务端点。',
}
function StorageProvider({ value, onChange }) {
  const [open, setOpen] = useState(false)
  return (
    <div className="storage-select">
      <button
        className="type-trigger"
        aria-haspopup="menu"
        aria-expanded={open}
        aria-label={'服务商，' + value.name}
        onClick={() => setOpen(!open)}
        onPointerDown={(e) => {
          if (open) e.stopPropagation()
        }}
      >
        <span>{value.name}</span>
        <ChevronDown size={15} />
      </button>
      {open && (
        <Menu className="type-menu" label="对象存储服务商" close={() => setOpen(false)}>
          {providers.map((p) => (
            <button
              key={p.id}
              role="menuitemradio"
              aria-checked={p === value}
              onClick={() => {
                onChange(p)
                setOpen(false)
              }}
            >
              <span>{p.name}</span>
              {p === value && <Check size={15} />}
            </button>
          ))}
        </Menu>
      )}
    </div>
  )
}

export function ImageSettings({ project, save }) {
  const stored = project?.storage || defaults
  const [draft, setDraft] = useState(stored)
  const [keys, setKeys] = useState(emptyKeys)
  const [status, setStatus] = useState(null)
  const [busy, setBusy] = useState(false)
  const [testing, setTesting] = useState(false)
  const testId = useRef(0)
  function clearResult() {
    testId.current++
    setTesting(false)
    setStatus(null)
  }
  const cloud = draft.mode === 'cloud'
  const native = !!project?.saveStorage
  const provider = providerFor(draft.provider)
  const sameAccount =
    stored.mode === 'cloud' && stored.provider === draft.provider && stored.endpoint === draft.endpoint
  const change = (patch) => {
    setDraft({ ...draft, ...patch })
    clearResult()
  }
  function choose(p) {
    if (p === provider) return
    setKeys(emptyKeys)
    change({ ...defaults, mode: 'cloud', provider: p.id, folder: draft.folder })
  }
  function field(key, label, placeholder, credential = false) {
    const id = 'storage-' + key
    return (
      <label className="storage-field" htmlFor={id}>
        <span>{label}</span>
        <input
          id={id}
          type={key === 'secret' ? 'password' : 'text'}
          autoComplete="off"
          disabled={credential && !native}
          spellCheck={false}
          placeholder={
            credential
              ? !native
                ? '桌面端配置'
                : sameAccount
                  ? '已保存在系统钥匙串'
                  : placeholder
              : placeholder
          }
          value={credential ? keys[key] : draft[key]}
          onChange={(e) => {
            if (credential) {
              setKeys({ ...keys, [key]: e.target.value })
              clearResult()
            } else change({ [key]: e.target.value })
          }}
        />
      </label>
    )
  }
  function suppliedKeys() {
    if (!native || !cloud) return null
    if (!keys.access && !keys.secret && sameAccount) return null
    if (!keys.access.trim() || !keys.secret.trim()) throw Error(connectionErrors.credentials)
    return keys
  }
  async function testConnection() {
    if (!project?.testStorage) {
      setStatus({ text: '请在桌面端测试连接。预览未发起请求。' })
      return
    }
    let config, credentials
    try {
      config = validateConnection(draft)
      credentials = suppliedKeys()
    } catch (error) {
      setStatus({ error: true, text: error.message })
      return
    }
    const request = ++testId.current
    setTesting(true)
    setStatus(null)
    try {
      const result = await project.testStorage(config, credentials)
      if (request !== testId.current) return
      setStatus(
        result?.ok
          ? { success: true, text: '连接成功，未检查上传权限。' }
          : { error: true, text: connectionErrors[result?.code] || connectionErrors.unreachable },
      )
    } catch {
      if (request === testId.current) setStatus({ error: true, text: connectionErrors.unreachable })
    } finally {
      if (request === testId.current) setTesting(false)
    }
  }
  async function apply() {
    setBusy(true)
    try {
      const config = validateStorage(draft)
      await save(config, suppliedKeys())
      setDraft(config)
      setKeys(emptyKeys)
      setStatus({ text: native || !cloud ? '已应用到当前项目' : '已保存预览配置，尚未启用上传' })
    } catch (e) {
      setStatus({ error: true, text: e.message })
    } finally {
      setBusy(false)
    }
  }
  const folder = draft.folder.trim().replace(/\/+$/, '') || 'images'
  const path = cloud
    ? [
        draft.base.trim().replace(/\/+$/, '') || 'https://cdn.example.com',
        draft.prefix.trim().replace(/\/+$/, ''),
        'photo.png',
      ]
        .filter(Boolean)
        .join('/')
    : imageLink(project?.files.find((f) => f.id === project.current)?.folder, 'photo.png', folder)
  return (
    <section aria-labelledby="settings-images" className="storage-section">
      <div className="layout-heading">
        <h2 id="settings-images" tabIndex={-1}>
          图片存储
        </h2>
        <span className="storage-project">{project?.name || '未打开项目'}</span>
      </div>
      <div className="preference-line">
        <span>保存位置</span>
        <div className="segments" role="group" aria-label="保存位置">
          <button aria-pressed={!cloud} onClick={() => change({ mode: 'local' })}>
            <Folder size={15} />
            项目目录
          </button>
          <button aria-pressed={cloud} onClick={() => change({ mode: 'cloud' })}>
            <Cloud size={15} />
            对象存储
          </button>
        </div>
      </div>
      {cloud && (
        <div className="preference-line">
          <span>服务商</span>
          <StorageProvider value={provider} onChange={choose} />
        </div>
      )}
      <div className="storage-fields">
        {cloud && (
          <>
            {provider.endpoint && field('endpoint', '服务端点', provider.endpoint)}
            <div className="storage-pair">
              {field(
                'bucket',
                provider.id === 'kodo' ? '空间名称' : '存储桶',
                provider.id === 'cos' ? 'notes-1250000000' : 'my-notes',
              )}
              {provider.region && field('region', '地域', provider.region)}
            </div>
            <div className="storage-pair">
              {field('base', '访问域名', 'https://cdn.example.com')}
              {field('prefix', '上传目录', '留空则上传到根目录')}
            </div>
            <div className="storage-pair">
              {field(
                'access',
                provider.id === 'cos' ? 'SecretId' : provider.id === 'kodo' ? 'AccessKey' : 'Access Key ID',
                '填写访问密钥',
                true,
              )}
              {field(
                'secret',
                provider.id === 'cos'
                  ? 'SecretKey'
                  : provider.id === 'oss'
                    ? 'AccessKey Secret'
                    : provider.id === 'kodo'
                      ? 'SecretKey'
                      : 'Secret Access Key',
                '填写密钥密码',
                true,
              )}
            </div>
          </>
        )}
        {field('folder', cloud ? '本地副本目录' : '图片目录', 'images')}
      </div>
      <div className="storage-example">
        <ArrowRight size={14} />
        <code>{path}</code>
      </div>
      <p className="shortcut-tip">
        {cloud
          ? '上传成功后写入图片直链，失败时保留本地引用。'
          : '粘贴、拖入或选择的图片将统一放在项目根目录下，自动生成相对路径。'}
      </p>
      {cloud && (
        <p className="storage-credential">
          <KeyRound size={14} />
          {native
            ? '密钥存入系统钥匙串，仅供当前项目使用。'
            : '预览只保存非敏感配置。请在桌面端填写密钥以启用上传。'}
        </p>
      )}
      <div className="storage-actions">
        <span
          className={status?.error ? 'storage-error' : status?.success ? 'storage-success' : ''}
          role={status?.error ? 'alert' : 'status'}
        >
          {status?.success && <CircleCheck size={15} />}
          {status?.error && <CircleAlert size={15} />}
          {status?.text || (testing ? '正在检查存储桶访问权限…' : '仅影响新图片，已有图片不会重新上传')}
        </span>
        <div className="storage-buttons">
          {cloud && (
            <button
              className="storage-test"
              aria-busy={testing}
              disabled={!project || busy || testing}
              onClick={testConnection}
              title="只检查存储桶访问权限，不上传文件或保存设置"
            >
              {testing ? <LoaderCircle size={15} /> : <PlugZap size={15} />}
              {testing ? '测试中…' : '测试连接'}
            </button>
          )}
          <button disabled={!project || busy || testing} onClick={apply}>
            {busy ? '保存中…' : '保存设置'}
          </button>
        </div>
      </div>
    </section>
  )
}
