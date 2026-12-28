// Exercise the desktop build with a delayed, controllable IPC peer. No CLI,
// filesystem calls, network access or credentials are required by this test.
import { chromium } from 'playwright'
import assert from 'node:assert/strict'

const browser = await chromium.launch()
const page = await browser.newPage({ viewport: { width: 1280, height: 800 } })
const errors = []
page.on('pageerror', (e) => errors.push(e.message))
page.setDefaultTimeout(3500)
await page.addInitScript(() => {
  const jobs = []
  const commands = []
  const callbacks = []
  const installed = { codex: { available: true, path: '/opt/bin/codex' }, claude: { available: false } }
  let opened = 0
  window.peer = { jobs, commands }
  Object.defineProperty(navigator, 'clipboard', {
    value: {
      writeText: async (text) => {
        window.peer.copied = text
      },
    },
  })
  window.__TAURI_INTERNALS__ = {
    transformCallback(fn) {
      return callbacks.push(fn) - 1
    },
    async invoke(name, args) {
      commands.push(name)
      switch (name) {
        case 'recent_projects':
          return []
        case 'set_dirty':
          return
        case 'open_project': {
          const name = opened++ ? '乙' : '甲'
          return {
            id: name,
            preferenceKey: name,
            name,
            folders: [],
            images: [],
            notes: [{ path: 'README.md', version: 'v1', raw: '# ' + name + '\n\n待修改文字' }],
          }
        }
        case 'open_external':
          window.peer.opened = args.url
          return
        case 'local_agents':
          return installed
        case 'agent_models':
          return args.provider === 'codex'
            ? [
                { id: 'local-codex', name: 'GPT Test', default: true, efforts: ['low', 'high', 'xhigh'] },
                { id: 'small', name: 'Small', efforts: ['low'] },
              ]
            : [{ id: 'sonnet', name: 'Sonnet', efforts: ['low', 'high'], default: true }]
        case 'answer_agent':
          window.peer.decision = args
          return
        case 'refresh_project': {
          const notes = window.peer.files || []
          window.peer.files = null
          return { id: args.id, notes, removed: [], images: [], folders: [], skipped: 0 }
        }
        case 'choose_agent':
          installed[args.provider] = { available: true, custom: true, path: '/selected/claude' }
          return installed
        case 'run_agent':
          return new Promise((resolve, reject) =>
            jobs.push({ ...args.request, resolve, reject, stream: args.stream }),
          )
        case 'stop_agent':
          jobs.find((j) => j.job === args.job).reject('已停止')
          return
        case 'edit_project':
          if (args.op.kind === 'save' && args.id === '甲' && args.path === 'README.md') return 'just-saved'
          if (args.op.kind !== 'verify' || args.op.version !== 'v1' || args.id !== '甲')
            throw Error('错误的写入请求')
          if (window.peer.changed) throw '磁盘上的文件已被修改'
          return ''
        default:
          throw Error('Unexpected IPC ' + name)
      }
    },
  }
})
const button = (name) => page.getByRole('button', { name, exact: true })
const title = (name) => page.getByTitle(name, { exact: true })
const input = page.locator('.composer textarea')
const editor = page.locator('.cm-content')
const press = (key) => page.keyboard.press(key)
const open = () => button('打开本地项目').click()
const send = async (question) => {
  if (question) await input.fill(question)
  await page.locator('.send').click()
  await button('停止回复').waitFor()
}
const finish = (text) => page.evaluate((text) => window.peer.jobs.at(-1).resolve(text), text)
const lastJob = () =>
  page.evaluate(() => {
    const { project, provider, job, prompt, conversation } = window.peer.jobs.at(-1)
    return { project, provider, job, prompt, conversation }
  })
const polish = async () => {
  await page.locator('.cm-line').filter({ hasText: '待修改文字' }).click()
  await press('Home')
  await press('Shift+End')
  await press('@')
  await page.getByRole('option', { name: '润色文字', exact: true }).click()
  await page.locator('.pin-sample').waitFor()
}
const shot = (name) => page.screenshot({ path: '/tmp/isle-agent-' + name + '.png' })
try {
  await page.goto(new URL('../dist/desktop/index.html', import.meta.url).href)
  await open()
  await editor.waitFor()
  assert(!(await page.evaluate(() => window.peer.commands.includes('local_agents'))))
  await polish()
  await title('查看发送内容与权限').click()
  const preview = await page.locator('.target-preview>div').textContent()
  assert.match(preview, /【选区开始】待修改文字【选区结束】/)
  await title('关闭预览').click()
  await send()
  const first = await lastJob()
  assert.equal(first.provider, 'codex')
  assert.equal(first.prompt, preview)
  await page.evaluate(() => window.peer.jobs[0].stream.onmessage('部分文字'))
  await page.getByText('部分文字', { exact: true }).waitFor()
  assert.equal(await page.locator('.accept-revision').count(), 0)
  await page.locator('.journal .level1').click()
  await press('End')
  await page.keyboard.insertText(' 增补')
  await open()
  await page.locator('.file.active[title="乙/README.md"]').waitFor()
  await finish('**修订后的文字**')
  assert.equal(await page.locator('.messages').count(), 0)
  await input.fill('乙的草稿')
  await title('甲/README.md').click()
  await button('采纳并替换').waitFor()
  assert.match(await editor.innerText(), /待修改文字/)
  assert.equal(await page.locator('.revision-after strong').textContent(), '修订后的文字')
  await title('复制回复').click()
  assert.equal(await page.evaluate(() => window.peer.copied), '**修订后的文字**')
  await shot('review')
  await button('采纳并替换').click()
  await page.getByText('已采纳到草稿').waitFor()
  assert.match(await editor.innerText(), /增补[\s\S]*修订后的文字/)
  assert.equal(await editor.locator('.StrongEmphasis').innerText(), '修订后的文字')
  await press('ControlOrMeta+z')
  assert.match(await editor.innerText(), /待修改文字/)
  await title('乙/README.md').click()
  assert.equal(await input.inputValue(), '乙的草稿')
  assert.match(await editor.innerText(), /乙[\s\S]*待修改文字/)
  await title('甲/README.md').click()
  await send('追问')
  assert.equal((await lastJob()).conversation, first.conversation)
  await button('停止回复').click()
  await button('重试').click()
  const retry = await lastJob()
  assert.equal(retry.conversation, first.conversation)
  await page.evaluate(() => window.peer.jobs.at(-1).reject('登录已过期'))
  await page.getByText('登录已过期').waitFor()
  await button('重试').click()
  assert.equal((await lastJob()).prompt, retry.prompt)
  await finish('回答')
  await page.getByText('回答', { exact: true }).waitFor()
  await title('新对话').click()
  await send('请检查这段话的表述')
  const prefix = '**核心观点是对的，但技术表述不够严谨。**'
  const delta = (text) => page.evaluate((text) => window.peer.jobs.at(-1).stream.onmessage(text), text)
  const rendered = page.locator('.messages .agent-markdown')
  const agentDivider = page.getByRole('separator', { name: 'Agent 栏宽度' })
  await delta(prefix.slice(0, -1))
  await agentDivider.press('Home')
  assert.equal(
    await page.locator('.agent-mode select').evaluate((el) => el.scrollWidth <= el.clientWidth),
    true,
  )
  await delta('*')
  await rendered.locator('strong').waitFor()
  await agentDivider.press('Enter')
  await button('停止回复').waitFor()
  const sample = [
    prefix,
    '主要有三个问题：',
    '1. **「对话模型」不准确。** 大语言模型本质上是语言模型，对话只是它的一种应用形式。\n2. **「数字黑盒」容易引起误解。**黑盒通常指模型内部的决策过程缺乏可解释性。\n3. **「无论参数量有多大」这个观点成立。** 模型不会自动获得访问数据库的能力。',
    '建议改成：',
    '> 在聊 MCP 之前，我们必须先认清一个底层事实：**无论参数量有多大、推理能力有多强，大语言模型（LLM）本身都无法直接与外部世界交互。**',
  ].join('\n\n')
  await finish(sample)
  await rendered.locator('blockquote strong').waitFor()
  assert.equal(await rendered.locator('ol > li').count(), 3)
  assert.equal(await rendered.locator('strong').count(), 5)
  assert.doesNotMatch(await rendered.innerText(), /\*\*|^>/m)
  await rendered.evaluate((el) => (el.closest('.messages').scrollTop = 0))
  await shot('markdown')
  await page.locator('.sent-context summary').click()
  assert.match(await page.locator('.sent-context[open] div').innerText(), /请检查这段话的表述/)
  await page.locator('.sent-context summary').click()
  await title('复制回复').click()
  assert.equal(await page.evaluate(() => window.peer.copied), sample)
  await send('格式和链接')
  await finish(
    [
      '## 小节',
      '- *斜体* 和 ~~删除~~\n  - `**原样**`',
      '```js\nconst value = "**代码**"\n```',
      '| 名称 | 说明 |\n| --- | ---: |\n| **一** | 二 |',
      '[文档](https://example.org/help) [危险](javascript:alert(1)) ![图片](https://example.org/never.png)',
      '[https://example.org/label](https://example.org/destination)',
      '<img src=x onerror="window.peer.injected=true">',
    ].join('\n\n'),
  )
  const rich = rendered.last()
  assert.equal((await rich.locator('h2').innerText()).trim(), '小节')
  assert.equal(await rich.locator('ul ul code').textContent(), '**原样**')
  assert.equal(await rich.locator('pre code').first().textContent(), 'const value = "**代码**"')
  assert.equal(await rich.locator('em,del').count(), 2)
  assert.equal(await rich.locator('td strong').textContent(), '一')
  assert.equal(await rich.locator('script,img,[href^="javascript:"]').count(), 0)
  await rich.getByRole('link', { name: '文档' }).click()
  assert.equal(await page.evaluate(() => window.peer.opened), 'https://example.org/help')
  assert.equal(await rich.getByRole('link', { name: '危险' }).count(), 0)
  assert.equal(
    await rich.getByRole('link', { name: 'https://example.org/label' }).getAttribute('href'),
    'https://example.org/destination',
  )
  assert.equal(await page.evaluate(() => window.peer.injected), undefined)
  await shot('markdown-more')
  await title('对话历史').click()
  await page.getByRole('menuitemradio', { name: /润色文字/ }).click()
  await title('选择本地 Agent').click()
  await shot('menu')
  await page.getByRole('menuitemradio', { name: /Claude Code/ }).click()
  await button('未找到 Claude Code，选择程序').waitFor()
  await title('查看发送内容与权限').click()
  await title('复制完整提示词').waitFor()
  await title('关闭预览').click()
  await button('未找到 Claude Code，选择程序').click()
  await title('新对话').click()
  await title('移除引用').click()
  await send('不带文稿')
  const second = await lastJob()
  assert.equal(second.provider, 'claude')
  assert.notEqual(second.conversation, first.conversation)
  assert.equal(second.prompt, '不带文稿')
  await finish('好的')
  await page.getByText('好的', { exact: true }).waitFor()
  await polish()
  await send()
  await page.locator('.cm-line').filter({ hasText: '待修改文字' }).click()
  await press('End')
  await press('Backspace')
  await finish('旧建议')
  await page.getByText('原位置已变化，请重新引用').waitFor()
  assert.equal(await page.locator('.accept-revision').count(), 0)
  await press('ControlOrMeta+z')
  await polish()
  await send()
  await finish('外部修改测试')
  await page.evaluate(() => {
    window.peer.changed = true
  })
  await button('采纳并替换').click()
  await page.getByText('磁盘上的文件已被修改').waitFor()
  assert.match(await editor.innerText(), /待修改文字/)
  await page.evaluate(() => {
    window.peer.changed = false
  })
  await title('对话历史').click()
  await page.getByRole('menuitemradio', { name: /Codex · 润色文字/ }).click()
  await polish()
  await page.getByLabel('回复方式').selectOption('append')
  await send('续写这一句')
  assert.equal((await lastJob()).conversation, first.conversation)
  assert.equal((await lastJob()).provider, 'codex')
  await finish('，放弃这次续写。')
  await button('放弃').click()
  assert.doesNotMatch(await editor.innerText(), /放弃这次续写/)
  await send('再试一次')
  await finish('，接着写。')
  await button('采纳并插入').click()
  await page.locator('.cm-line').filter({ hasText: '待修改文字，接着写。' }).waitFor()
  // Keep model IDs and effort choices scoped to the selected CLI.
  const option = (name) => page.getByRole('menuitemradio', { name, exact: true })
  await title('选择模型').click()
  await option('GPT Test').click()
  await title('思考强度').click()
  await option('超高 xhigh').click()
  await title('选择模型').click()
  await option('Small').click()
  await title('思考强度').click()
  assert.equal(await option('超高 xhigh').count(), 0)
  await press('Escape')
  await title('选择模型').click()
  await option('GPT Test').click()
  await title('思考强度').click()
  await option('高 high').click()
  await title('权限模式').click()
  await shot('permissions')
  await option('自动接受编辑').click()
  await input.fill('直接修改文稿')
  await button('保存并发送给 Codex').click()
  await button('停止回复').waitFor()
  const active = await page.evaluate(() => window.peer.jobs.at(-1).options)
  assert.deepEqual(active, { model: 'local-codex', effort: 'high', permission: 'edits' })
  assert.match((await lastJob()).prompt, /直接编辑磁盘/)
  await page.evaluate(() => {
    window.peer.jobs.at(-1).stream.onmessage({ approval: { id: 'A', title: '执行命令', detail: '示例操作' } })
    window.peer.files = [
      { path: 'README.md', version: 'updated', raw: '# 甲\n\n助手写入' },
      { path: '新文件.md', version: 'created', raw: '# 新文件' },
    ]
  })
  await button('允许一次').click()
  assert.equal(await page.evaluate(() => window.peer.decision.allow), true)
  await finish('已修改')
  await page.locator('.cm-line').filter({ hasText: '助手写入' }).waitFor()
  assert.equal(await page.locator('.path .unsaved-dot').count(), 0)
  assert.equal(await page.locator('.accept-revision').count(), 0)
  await page.locator('.file[title="甲/新文件.md"]').waitFor()
  await shot('direct')
  await send('再改一次')
  await page.locator('.cm-line').filter({ hasText: '助手写入' }).click()
  await press('End')
  await page.keyboard.insertText('我的草稿')
  await page.evaluate(() => {
    window.peer.files = [{ path: 'README.md', version: 'v3', raw: '# 甲\n\n另一版本' }]
  })
  await button('停止回复').click()
  await button('载入磁盘版本').waitFor()
  assert.match(await editor.innerText(), /我的草稿/)
  await button('载入磁盘版本').click()
  await page.locator('.cm-line').filter({ hasText: '另一版本' }).waitFor()
  await editor.focus()
  await press('ControlOrMeta+z')
  assert.match(await editor.innerText(), /我的草稿/)
  await title('选择本地 Agent').click()
  await page.getByRole('menuitem', { name: 'Agent 接入设置' }).click()
  await page.getByRole('switch', { name: '启用 Claude Code' }).waitFor()
  await button('设为默认 Claude Code').click()
  await page.getByRole('switch', { name: '启用 Codex' }).click()
  await page.getByLabel('新对话权限').selectOption('supervised')
  await shot('providers')
  await button('返回文稿').click()
  assert.equal(await page.locator('.model').innerText(), 'Claude Code')
  await title('选择本地 Agent').click()
  assert.equal(await page.getByRole('menuitemradio', { name: /Codex/ }).count(), 0)
  await press('Escape')
  await title('选择模型').click()
  await option('Sonnet').click()
  await title('思考强度').click()
  await option('低 low').click()
  await page.reload()
  await open()
  await page.locator('.summon').click()
  assert.equal(await page.locator('.model').innerText(), 'Claude Code')
  assert.match(await title('选择模型').innerText(), /Sonnet/)
  assert.match(await title('权限模式').innerText(), /监督/)
  await title('权限模式').click()
  await option('自动接受编辑').click()
  await agentDivider.press('Home')
  for (const selector of ['.agent-top', '.compose-actions', '.status']) {
    assert(await page.locator(selector).evaluate((el) => el.scrollWidth <= el.clientWidth))
  }
  await agentDivider.press('Enter')
  await title('权限模式').click()
  await option('完全访问').click()
  await send('测试权限')
  assert.deepEqual(await page.evaluate(() => window.peer.jobs.at(-1).options), {
    model: 'sonnet',
    effort: 'low',
    permission: 'full',
  })
  await finish('完成')
  await title('新对话').click()
  assert.match(await title('权限模式').innerText(), /监督/)
  await title('选择本地 Agent').click()
  await page.getByRole('menuitem', { name: 'Agent 接入设置' }).click()
  await page.getByRole('switch', { name: '启用 Claude Code' }).click()
  await button('返回文稿').click()
  await button('前往设置选择 Agent').waitFor()
  assert(!(await input.isVisible()))
  assert.deepEqual(errors, [])
  console.log(
    'Desktop Agent Markdown, context, streaming, follow-up, provider, cancellation, conflict and isolation checks passed',
  )
} catch (e) {
  console.error(
    errors,
    (
      await page
        .locator('.assistant')
        .innerText()
        .catch(() => '')
    ).slice(-450),
  )
  await shot('failure')
  throw e
} finally {
  await browser.close()
}
