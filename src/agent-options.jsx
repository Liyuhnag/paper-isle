import { useEffect, useRef, useState } from 'react'
import {
  Asterisk,
  Brain,
  Check,
  ChevronDown,
  Cpu,
  FolderOpen,
  RefreshCw,
  ShieldCheck,
  ShieldAlert,
  SquarePen,
} from 'lucide-react'
import { Codex } from './art'
import { Menu } from './controls'
import { desktop } from './desktop'
import { provider } from './agent-chat'

export const permissions = {
  review: ['只读建议', '仅发送引用和问题，采纳后才更新草稿。'],
  supervised: ['监督', '在项目中工作，按 CLI 要求确认文件改动和命令。'],
  edits: ['自动接受编辑', '直接修改项目文件。其他操作可能需要确认。'],
  auto: ['自动审核', '由助手审核操作，必要时再向你询问。'],
  full: ['完全访问', '允许执行命令和修改项目外的文件，无需逐次确认。仅用于可信项目。'],
}

const names = Object.keys(provider)
const key = 'paper-isle.agents.v1'
const defaults = { enabled: names, primary: names[0], permission: 'review', choices: {} }

function readPrefs() {
  if (desktop) {
    try {
      const prefs = JSON.parse(localStorage.getItem(key))
      if (
        Array.isArray(prefs?.enabled) &&
        prefs.enabled.every((name) => names.includes(name)) &&
        (!prefs.enabled.length || prefs.enabled.includes(prefs.primary)) &&
        Object.hasOwn(permissions, prefs.permission) &&
        prefs.permission !== 'full'
      )
        return { ...defaults, ...prefs }
    } catch {}
  }
  return defaults
}

export function useAgentPreferences() {
  const [prefs, setPrefs] = useState(readPrefs)
  const [temporary, setTemporary] = useState(false)
  const [programs, setPrograms] = useState(null)
  const [error, setError] = useState('')
  const [catalogs, setCatalogs] = useState({})
  const pending = useRef({})
  function update(changes) {
    const next = { ...prefs, ...changes }
    setPrefs(next)
    try {
      localStorage.setItem(key, JSON.stringify(next))
    } catch {
      setTemporary(true)
    }
  }
  function toggle(name) {
    const enabled = prefs.enabled.includes(name)
      ? prefs.enabled.filter((n) => n !== name)
      : [...prefs.enabled, name]
    update({ enabled, primary: enabled.includes(prefs.primary) ? prefs.primary : enabled[0] || '' })
  }
  async function inspect(name, reset = false) {
    try {
      const result = name ? await desktop.chooseAgent(provider[name], reset) : await desktop.agents()
      setPrograms(result)
      setError('')
      if (name && result[provider[name]]?.path !== programs?.[provider[name]]?.path) {
        update({ choices: { ...prefs.choices, [name]: {} } })
        delete pending.current[name]
        setCatalogs((old) => ({ ...old, [name]: null }))
      }
    } catch (e) {
      setError(String(e))
    }
  }
  async function load(name, force = false) {
    if (!name || !prefs.enabled.includes(name) || pending.current[name] || (catalogs[name]?.items && !force))
      return
    const task = desktop.agentModels(provider[name])
    pending.current[name] = task
    setCatalogs((old) => ({ ...old, [name]: { loading: true } }))
    try {
      const items = await task
      if (pending.current[name] === task) setCatalogs((old) => ({ ...old, [name]: { items } }))
    } catch (e) {
      if (pending.current[name] === task) setCatalogs((old) => ({ ...old, [name]: { error: String(e) } }))
    } finally {
      if (pending.current[name] === task) delete pending.current[name]
    }
  }
  return {
    ...prefs,
    update,
    toggle,
    inspect,
    load,
    programs,
    error,
    temporary,
    catalogs,
    reset: () => update(defaults),
    isDefault: JSON.stringify(prefs) === JSON.stringify(defaults),
  }
}

export function AgentSettings({ prefs }) {
  useEffect(() => {
    prefs.inspect()
  }, [])
  return (
    <section aria-labelledby="settings-agents">
      <div className="layout-heading">
        <h2 id="settings-agents" tabIndex={-1}>
          Agent 接入
        </h2>
        <button className="compare-link" onClick={() => prefs.inspect()}>
          <RefreshCw size={14} />
          重新检测
        </button>
      </div>
      <p className="agent-hint">选择在侧栏中可用的本机助手。登录和计费由各自的 CLI 管理。</p>
      {names.map((name) => {
        const info = prefs.programs?.[provider[name]]
        const enabled = prefs.enabled.includes(name)
        return (
          <div className="agent-provider" key={name}>
            <div className="agent-provider-title">
              {name === 'Codex' ? <Codex /> : <Asterisk size={19} className="claude-icon" />}
              <b>{name}</b>
              <small data-ready={!!info?.available}>
                {info ? (info.available ? '已安装' : '未找到') : '检测中'}
              </small>
              <span className="fill" />
              {enabled && (
                <button
                  className="agent-default"
                  aria-label={'设为默认 ' + name}
                  aria-pressed={prefs.primary === name}
                  onClick={() => prefs.update({ primary: name })}
                >
                  {prefs.primary === name ? (
                    <>
                      <Check size={14} />
                      默认助手
                    </>
                  ) : (
                    '设为默认'
                  )}
                </button>
              )}
              <button
                role="switch"
                className="agent-switch"
                aria-label={'启用 ' + name}
                aria-checked={enabled}
                onClick={() => prefs.toggle(name)}
              >
                <i />
              </button>
            </div>
            {enabled && (
              <div className="agent-path">
                <span title={info?.path}>{info?.path || '选择本机可执行文件'}</span>
                {info?.custom && <button onClick={() => prefs.inspect(name, true)}>自动检测</button>}
                <button aria-label={'选择 ' + name + ' 程序'} onClick={() => prefs.inspect(name)}>
                  <FolderOpen size={14} />
                  选择程序
                </button>
              </div>
            )}
          </div>
        )
      })}
      {prefs.error && (
        <p role="alert" className="theme-error">
          {prefs.error}
        </p>
      )}
      {prefs.temporary && <p role="status">这些偏好仅本次生效。</p>}
      <div className="preference-line agent-default-mode">
        <span>新对话权限</span>
        <select
          aria-label="新对话权限"
          value={prefs.permission}
          onChange={(e) => prefs.update({ permission: e.target.value })}
        >
          {Object.entries(permissions)
            .filter(([id]) => id !== 'full')
            .map(([id, [name]]) => (
              <option key={id} value={id}>
                {name}
              </option>
            ))}
        </select>
      </div>
      <p className="agent-hint">
        {permissions[prefs.permission][1]}{' '}
        模型和思考强度在对话框中选择，按助手记住上次选择。完全访问仅在当前对话中开启。
      </p>
    </section>
  )
}

export function PermissionMenu({ value, select, close }) {
  return (
    <Menu className="permission-menu" label="权限模式" close={close}>
      <b className="menu-label">权限模式</b>
      {Object.entries(permissions).map(([id, [name, hint]]) => (
        <button
          key={id}
          role="menuitemradio"
          aria-checked={value === id}
          aria-label={name}
          onClick={() => select(id)}
        >
          {id === 'full' ? (
            <ShieldAlert size={16} />
          ) : id === 'edits' ? (
            <SquarePen size={16} />
          ) : (
            <ShieldCheck size={16} />
          )}
          <span>
            <strong>{name}</strong>
            <small>{hint}</small>
          </span>
          {value === id && <Check className="tick" size={15} />}
        </button>
      ))}
      <div className="agent-program">在只读建议与项目操作之间切换会新开对话，之前的内容可从历史查看。</div>
    </Menu>
  )
}

const effortLabel = {
  none: '关闭',
  minimal: '最低',
  low: '低',
  medium: '中',
  high: '高',
  xhigh: '超高',
  max: '最高',
  ultra: '极高',
  persistent: '持续',
}
export function effortName(effort) {
  return effort ? effortLabel[effort] || effort : '默认'
}

export function AgentModelControls({ name, prefs, busy, panel, setPanel }) {
  const catalog = prefs.catalogs[name]
  const { model, effort, label } = prefs.choices[name] || {}
  const list = catalog?.items || []
  const selected = model ? list.find((item) => item.id === model) : list.find((item) => item.default)
  const efforts = selected?.efforts ?? []
  const title = model ? selected?.name || label || model : '默认模型'
  const close = () => setPanel('')
  const choosingModel = panel === 'models'
  function change(choice) {
    const displayName = list.find((item) => item.id === choice.model)?.name
    prefs.update({ choices: { ...prefs.choices, [name]: { ...choice, label: displayName } } })
    close()
  }
  function open(which) {
    prefs.load(name)
    setPanel(panel === which ? '' : which)
  }
  return (
    <div className="agent-tuning">
      <button
        title="选择模型"
        aria-label={'选择模型，' + title}
        aria-haspopup="menu"
        aria-expanded={choosingModel}
        disabled={busy}
        onClick={() => open('models')}
      >
        <Cpu size={14} />
        <span>{title}</span>
        <ChevronDown size={12} />
      </button>
      <button
        title="思考强度"
        aria-label={'思考强度，' + effortName(effort)}
        aria-haspopup="menu"
        aria-expanded={panel === 'effort'}
        disabled={busy}
        onClick={() => open('effort')}
      >
        <Brain size={14} />
        <span>
          <span className="effort-prefix">思考 · </span>
          {effortName(effort)}
        </span>
        <ChevronDown size={12} />
      </button>
      {(choosingModel || panel === 'effort') && (
        <Menu className="agent-options-list" label={choosingModel ? '可用模型' : '思考强度'} close={close}>
          <b className="menu-label">{choosingModel ? name + ' · 模型' : title + ' · 思考强度'}</b>
          <button
            role="menuitemradio"
            aria-checked={choosingModel ? !model : !effort}
            onClick={() => change(choosingModel ? {} : { model })}
          >
            {choosingModel ? '跟随 CLI 默认模型' : '使用默认强度'}
            {(choosingModel ? !model : !effort) && <Check className="tick" size={15} />}
          </button>
          {choosingModel
            ? list
                .filter((item) => item.id)
                .map((item) => (
                  <button
                    key={item.id}
                    role="menuitemradio"
                    aria-checked={model === item.id}
                    title={item.id}
                    onClick={() =>
                      change({ model: item.id, effort: item.efforts.includes(effort) ? effort : undefined })
                    }
                  >
                    <span>{item.name}</span>
                    {item.id === model && <Check className="tick" size={15} />}
                  </button>
                ))
            : efforts.map((value) => (
                <button
                  key={value}
                  role="menuitemradio"
                  aria-checked={effort === value}
                  onClick={() => change({ model, effort: value })}
                >
                  {effortName(value)} <small>{value}</small>
                  {value === effort && <Check className="tick" size={15} />}
                </button>
              ))}
          {catalog?.loading && <div className="agent-program">正在读取本机模型…</div>}
          {catalog?.error && (
            <div className="agent-program" role="alert">
              {catalog.error}
            </div>
          )}
          {!choosingModel && !efforts.length && catalog?.items && (
            <div className="agent-program">此模型没有提供可调整的思考档位。</div>
          )}
          <div className="menu-rule" />
          <button role="menuitem" disabled={catalog?.loading} onClick={() => prefs.load(name, true)}>
            <RefreshCw size={14} />
            刷新模型列表
          </button>
        </Menu>
      )}
    </div>
  )
}
