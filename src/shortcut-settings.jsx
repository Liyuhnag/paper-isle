import { useState } from 'react'
import { ChevronDown, Plus, Pencil, Trash2, Check, Code2, Sparkles } from 'lucide-react'
import { commandList } from './commands'
import { aiActions } from './ai-commands'
import { triggerSymbol, validAlias } from './shortcuts'

const label = { markdown: 'Markdown 语法', ai: 'AI 助手' }
const id = (kind, title) => kind + '/' + title

function aliasError(prefs, kind, title, alias) {
  if (!alias) return ''
  if (!validAlias(alias)) return '请用 1 至 16 个字母、数字或汉字'
  const conflict = Object.keys(prefs.aliases).find(
    (k) => k.startsWith(kind + '/') && k !== id(kind, title) && prefs.aliases[k] === alias,
  )
  return conflict ? '「' + conflict.slice(kind.length + 1) + '」已使用此简写' : ''
}

function AliasInput({ kind, title, prefs, change, editing, onDraft }) {
  const [draft, setDraft] = useState(null)
  const key = id(kind, title)
  const value = prefs.aliases[key] || ''
  const alias = editing ? editing.alias : (draft ?? value)
  const error = aliasError(prefs, kind, title, alias)
  return (
    <label className="alias-input">
      <span>{prefs[kind]}</span>
      <input
        aria-label={title ? title + '简写' : 'AI 命令简写'}
        placeholder="简写"
        value={alias}
        spellCheck={false}
        aria-invalid={!!error}
        autoComplete="off"
        onFocus={(e) => e.target.select()}
        onChange={(e) => {
          const text = e.target.value.normalize('NFKC').trim().toLowerCase()
          const next = text.startsWith(prefs[kind]) ? text.slice(1) : text
          if (editing) onDraft({ ...editing, alias: next })
          else setDraft(next)
        }}
        onKeyDown={(e) => {
          if (e.nativeEvent.isComposing || editing) return
          if (e.key === 'Enter') {
            e.preventDefault()
            if (!error) e.currentTarget.blur()
          }
          if (e.key === 'Escape') {
            e.preventDefault()
            setDraft(null)
          }
        }}
        onBlur={() => {
          if (!editing && !error && alias !== value) {
            const aliases = { ...prefs.aliases }
            if (alias) aliases[key] = alias
            else delete aliases[key]
            change({ aliases })
          }
          setDraft(null)
        }}
      />
      {error && (
        <span className="alias-error" role="alert">
          {error}
        </span>
      )}
    </label>
  )
}

function CommandList({ kind, prefs, change, editing, setEditing }) {
  const rows = commandList(kind, prefs)
  const markdown = kind === 'markdown'
  if (markdown) rows.sort((a, b) => Number(!!b.prefix?.startsWith('#')) - Number(!!a.prefix?.startsWith('#')))
  const title = editing?.title.trim() || ''
  const duplicate = rows.some((row) => row.title === title && title !== editing?.old)
  const base = aiActions[editing?.action]
  const invalid =
    editing &&
    (!title ||
      duplicate ||
      (!editing.content.trim() && editing.action !== 'ask') ||
      (!markdown && !!aliasError(prefs, kind, editing.old, editing.alias)))
  const instantKey = markdown ? 'instant' : 'aiInstant'

  function toggle(key) {
    change({
      hidden: prefs.hidden.includes(key) ? prefs.hidden.filter((k) => k !== key) : [...prefs.hidden, key],
    })
  }
  function save(event) {
    event.preventDefault()
    if (invalid) return
    const existing = editing.old
    const oldKey = id(kind, existing)
    const key = id(kind, title)
    const aliases = { ...prefs.aliases }
    const alias = markdown ? aliases[oldKey] : editing.alias
    if (existing) delete aliases[oldKey]
    if (alias) aliases[key] = alias
    if (base) {
      const prompts = { ...prefs.prompts }
      if (editing.content === base.prompt || !editing.content.trim()) delete prompts[editing.action]
      else prompts[editing.action] = editing.content
      change({ aliases, prompts })
    } else {
      const command = { kind, title, content: editing.content }
      change({
        aliases,
        custom: existing
          ? prefs.custom.map((c) => (c.kind === kind && c.title === existing ? command : c))
          : [...prefs.custom, command],
        hidden: existing ? prefs.hidden.map((k) => (k === oldKey ? key : k)) : prefs.hidden,
      })
    }
    setEditing(null)
  }
  function remove(name) {
    const aliases = { ...prefs.aliases }
    delete aliases[id(kind, name)]
    change({
      aliases,
      custom: prefs.custom.filter((c) => c.kind !== kind || c.title !== name),
      hidden: prefs.hidden.filter((key) => key !== id(kind, name)),
    })
    if (editing?.old === name) setEditing(null)
  }
  const form = editing && (
    <form
      className={'shortcut-form' + (markdown ? '' : ' ai-form')}
      onSubmit={save}
      onKeyDown={(e) => {
        if (e.key === 'Escape' && !e.nativeEvent.isComposing) {
          e.preventDefault()
          setEditing(null)
        }
      }}
    >
      {!base && (
        <div className="shortcut-name">
          <input
            aria-label="命令名称"
            placeholder={markdown ? '命令名称，如「会议记录」' : '命令名称，如「翻译成英文」'}
            maxLength={32}
            value={editing.title}
            autoFocus
            onChange={(e) => setEditing({ ...editing, title: e.target.value })}
          />
          {!markdown && (
            <AliasInput
              kind={kind}
              title={editing.old}
              prefs={prefs}
              editing={editing}
              onDraft={setEditing}
            />
          )}
        </div>
      )}
      <textarea
        rows={3}
        aria-label={markdown ? 'Markdown 片段' : 'AI 提示词'}
        autoFocus={!!base}
        placeholder={
          markdown
            ? '输入 Markdown，可用 {{选区}} 引用选中的文字'
            : '输入提示词，调用时自动附上光标位置或选区'
        }
        value={editing.content}
        onChange={(e) => setEditing({ ...editing, content: e.target.value })}
      />
      <div>
        {base && (
          <button
            type="button"
            className="restore-prompt"
            disabled={editing.content === base.prompt}
            onClick={() => setEditing({ ...editing, content: base.prompt })}
          >
            恢复默认提示词
          </button>
        )}
        {duplicate && (
          <span role="alert" className="theme-error">
            命令名称已存在
          </span>
        )}
        <div className="fill" />
        <button type="button" onClick={() => setEditing(null)}>
          取消
        </button>
        <button type="submit" disabled={invalid}>
          保存命令
        </button>
      </div>
    </form>
  )

  const addButton = (
    <button className="add-command" onClick={() => setEditing({ title: '', content: '', alias: '' })}>
      <Plus size={15} />
      {markdown ? '添加 Markdown 片段' : '添加 AI 提示词'}
    </button>
  )
  return (
    <div className="shortcut-options">
      {markdown ? (
        <p className="shortcut-tip">勾选要显示的命令。简写可填字母、汉字或数字，留空即可取消。</p>
      ) : (
        <div className="ai-settings-intro">
          <p className="shortcut-tip">点击提示词即可编辑。调用时会附上光标位置或选区。</p>
          {!editing && addButton}
        </div>
      )}
      {!markdown && !editing?.old && form}
      <div className={markdown ? 'shortcut-grid md-shortcuts' : 'ai-shortcuts'}>
        {rows.map((row) => {
          const key = id(kind, row.title)
          const active = !prefs.hidden.includes(key)
          const opened = editing?.old === row.title
          const prompt = row.content ?? aiActions[row.action]?.prompt
          const text = prefs.prompts[row.action] ?? prompt
          const configure = () =>
            setEditing({
              old: row.title,
              title: row.title,
              action: row.action,
              content: text,
              alias: row.shortcut || '',
            })
          const sourceOnly = row.action === 'explain' || row.action === 'check'
          return (
            <div className={markdown ? 'md-command' : 'ai-command'} key={key}>
              <div className="shortcut-item">
                <button role="checkbox" aria-checked={active} title={row.title} onClick={() => toggle(key)}>
                  <span className="shortcut-box">{active && <Check size={12} />}</span>
                  <span>{row.title}</span>
                </button>
                {sourceOnly && <small>YAML / XML</small>}
                {(!markdown || row.content) && !opened && (
                  <button aria-label={'编辑命令 ' + row.title} title="编辑命令" onClick={configure}>
                    <Pencil size={14} />
                  </button>
                )}
                {row.content && (
                  <button
                    aria-label={'删除命令 ' + row.title}
                    title="删除命令"
                    onClick={() => remove(row.title)}
                  >
                    <Trash2 size={14} />
                  </button>
                )}
                {(markdown || !opened || base) && (
                  <AliasInput
                    kind={kind}
                    title={row.title}
                    prefs={prefs}
                    change={change}
                    editing={opened && base ? editing : null}
                    onDraft={setEditing}
                  />
                )}
              </div>
              {!markdown &&
                (opened ? (
                  form
                ) : (
                  <button
                    className="prompt-line"
                    title={text || '留空，自由提问'}
                    onClick={configure}
                    aria-label={'编辑提示词 ' + row.title}
                  >
                    <span>{text || '留空，自由提问'}</span>
                  </button>
                ))}
            </div>
          )
        })}
      </div>
      <div className="preference-line shortcut-search instant">
        <div>
          简写直接应用
          <p className="shortcut-tip">
            {markdown
              ? prefs.instant
                ? '完整匹配后立即插入，无需确认'
                : '匹配简写后，按回车或 Tab 确认'
              : prefs.aiInstant
                ? '匹配后打开 AI 草稿，仍需手动发送'
                : '匹配简写后，按回车或 Tab 打开 AI 草稿'}
          </p>
        </div>
        <button
          role="switch"
          aria-label={markdown ? '简写直接应用' : 'AI 简写直接应用'}
          aria-checked={prefs[instantKey]}
          onClick={() => change({ [instantKey]: !prefs[instantKey] })}
        />
      </div>
      {markdown && (form || addButton)}
    </div>
  )
}

function Trigger({ kind, prefs, change }) {
  const [empty, setEmpty] = useState(false)
  const [invalid, setInvalid] = useState(false)
  const other = kind === 'markdown' ? 'ai' : 'markdown'
  return (
    <div className="shortcut-trigger">
      <input
        aria-label={label[kind] + '触发符'}
        value={empty ? '' : prefs[kind]}
        spellCheck={false}
        title="输入一个符号，与另一项相同时自动互换"
        onFocus={(e) => e.target.select()}
        onClick={(e) => e.target.select()}
        onBlur={() => {
          setEmpty(false)
          setInvalid(false)
        }}
        onKeyDown={(e) => {
          if (e.key === 'Enter' || e.key === 'Escape') {
            e.preventDefault()
            e.currentTarget.blur()
          }
        }}
        onChange={(e) => {
          const raw = e.target.value
          setEmpty(!raw)
          if (!raw) return
          const next = triggerSymbol(raw)
          setInvalid(!next)
          if (next) {
            change(next === prefs[other] ? { [kind]: next, [other]: prefs[kind] } : { [kind]: next })
            e.target.blur()
          } else e.target.select()
        }}
      />
      {invalid && <span role="alert">请输入单个符号</span>}
    </div>
  )
}

export function ShortcutSettings({ shortcuts, expanded, onExpand }) {
  const { prefs, change, temporary } = shortcuts
  const [drafts, setDrafts] = useState({})
  return (
    <section aria-labelledby="settings-commands">
      <h2 id="settings-commands" tabIndex={-1}>
        快捷命令
      </h2>
      <p className="shortcut-tip">点击符号即可更换触发键。输入另一项的符号可以互换。</p>
      {['markdown', 'ai'].map((kind) => {
        const open = expanded === kind
        const Icon = kind === 'markdown' ? Code2 : Sparkles
        const count = commandList(kind, prefs).filter((c) => !prefs.hidden.includes(id(kind, c.title))).length
        return (
          <div key={kind} id={'settings-' + kind} tabIndex={-1} className="shortcut-group">
            <div className="preference-line">
              <span>
                <Icon size={17} />
                {label[kind]}
              </span>
              <div className="fill" />
              <button
                className="manage-shortcut"
                aria-label={'管理' + label[kind]}
                aria-expanded={open}
                onClick={() => onExpand(open ? '' : kind)}
              >
                管理 {count}
                <ChevronDown size={14} />
              </button>
              <Trigger kind={kind} prefs={prefs} change={change} />
            </div>
            {open && (
              <CommandList
                kind={kind}
                prefs={prefs}
                change={change}
                editing={drafts[kind]}
                setEditing={(draft) => setDrafts((current) => ({ ...current, [kind]: draft }))}
              />
            )}
          </div>
        )
      })}
      <div className="preference-line shortcut-search" id="settings-pinyin" tabIndex={-1}>
        <div>
          拼音检索
          <p className="shortcut-tip">
            输入 {prefs.markdown}bg 或 {prefs.markdown}biaoge 查找表格
          </p>
        </div>
        <button
          role="switch"
          aria-label="拼音检索"
          aria-checked={prefs.pinyin}
          onClick={() => change({ pinyin: !prefs.pinyin })}
        />
      </div>
      {temporary && <p className="shortcut-tip">本机存储不可用，快捷命令仅本次有效。</p>}
    </section>
  )
}
