// The desktop bridge returns changed text plus a full listing of directories
// and images. Drive both the manual and watcher paths with isolated projects.
import assert from 'node:assert/strict'
import { chromium } from 'playwright'

const browser = await chromium.launch()
const page = await browser.newPage({ viewport: { width: 1240, height: 800 } })
page.setDefaultTimeout(3500)
const errors = []
page.on('pageerror', (e) => errors.push(e.message))
await page.addInitScript(() => {
  let opened = 0
  const watchers = {}
  const calls = []
  const files = {}
  const make = (path, raw) => ({ path, raw, version: raw })
  window.peer = { calls, files, watchers, signal: (id) => watchers[id].onmessage(id) }
  window.__TAURI_INTERNALS__ = {
    transformCallback() {
      return 1
    },
    async invoke(name, args) {
      switch (name) {
        case 'recent_projects':
          return []
        case 'set_dirty':
        case 'close_project':
          return
        case 'local_agents':
          return { codex: { available: true }, claude: { available: true } }
        case 'open_project': {
          const id = ['甲', '乙', '空'][opened++]
          watchers[id] = args.changes
          return {
            id,
            name: id,
            preferenceKey: id,
            watching: true,
            ...(files[id] = {
              notes: id === '空' ? [] : [make('README.md', '# ' + id), make('草稿/原文.md', '# 正文')],
              images: id === '空' ? [] : ['旧图.png'],
              folders: id === '空' ? [] : ['草稿'],
            }),
          }
        }
        case 'refresh_project': {
          const { id, versions } = args
          calls.push(id)
          if (window.peer.hold)
            await new Promise((resolve) => {
              window.peer.resume = resolve
            })
          const { notes, ...rest } = files[id]
          if (window.peer.fail) throw '没有权限访问该目录'
          return {
            id,
            ...rest,
            notes: notes.filter((n) => versions[n.path] !== n.version),
            removed: Object.keys(versions).filter((p) => !notes.some((n) => n.path === p)),
          }
        }
        default:
          throw Error('意外的调用 ' + name)
      }
    },
  }
})
const $ = (s) => page.locator(s)
const title = (name) => page.getByTitle(name, { exact: true })
const note = (path) => $('.file[title="' + path + '"]')
const editor = $('.cm-content')
const open = () => title('打开本地项目').click()
const refresh = () => title('重新读取项目').click()
const press = (key) => page.keyboard.press(key)
const signal = (id) => page.evaluate((id) => window.peer.signal(id), id)
const calls = () => page.evaluate(() => window.peer.calls)
const active = () => $('.file.active').getAttribute('title')
try {
  await page.goto(new URL('../dist/desktop/index.html', import.meta.url).href)
  await open()
  await title('草稿').click()
  const first = note('甲/草稿/原文.md')
  const id = await first.getAttribute('data-note-id')
  await first.click()
  await $('.summon').click()
  await $('.composer textarea').fill('未发送的消息')
  await editor.click()
  await press('End')
  await page.keyboard.insertText(' 未保存')
  await page.evaluate(() => {
    const p = window.peer.files.甲
    p.notes[1].path = '归档/新名字.md'
    p.notes.push({ path: '新增.md', raw: '# 新内容', version: 'v2' })
    p.folders = ['归档', '空目录']
    p.images = ['新图.png']
    p.moved = { 草稿: '归档', '草稿/原文.md': '归档/新名字.md' }
    window.peer.hold = true
  })
  await refresh()
  await $('.refresh-project[aria-busy="true"]').waitFor()
  await press('ControlOrMeta+r')
  assert.deepEqual(await calls(), ['甲'])
  await page.evaluate(() => {
    window.peer.hold = false
    window.peer.resume()
  })
  await note('甲/归档/新名字.md').waitFor()
  assert.equal(await active(), '甲/归档/新名字.md')
  assert.equal(await $('.file.active').getAttribute('data-note-id'), id)
  assert.match(await editor.innerText(), /未保存/)
  assert.equal(await $('.disk-conflict').count(), 0)
  assert.equal(await $('.composer textarea').inputValue(), '未发送的消息')
  assert.equal(await title('草稿').count(), 0)
  assert.equal(await title('空目录').count(), 1)
  assert.equal(await note('甲/旧图.png').count(), 0)
  assert.equal(await note('甲/新图.png').count(), 1)
  await note('甲/新增.md').click()
  await page.evaluate(() => {
    const p = window.peer.files.甲
    p.moved = {}
    p.notes[1] = { path: '归档/新名字.md', raw: '# 磁盘版本', version: 'v3' }
    p.notes[2] = { path: '新增.md', raw: '# 更新的正文', version: 'v4' }
  })
  await signal('甲')
  await page.getByText('更新的正文', { exact: true }).first().waitFor()
  await note('甲/归档/新名字.md').click()
  await $('.disk-conflict').waitFor()
  assert.match(await editor.innerText(), /未保存/)
  await page.evaluate(() => {
    const p = window.peer.files.甲
    p.notes.splice(1, 1)
    p.folders = []
  })
  await press('ControlOrMeta+r')
  await $('.recovered-note.active').waitFor()
  assert.match(await editor.innerText(), /未保存/)
  assert.equal(await title('归档').count(), 0)
  await note('甲/新增.md').click()
  await page.evaluate(() => window.peer.files.甲.notes.pop())
  await signal('甲')
  await note('甲/新增.md').waitFor({ state: 'detached' })
  assert.equal(await active(), '磁盘文件已删除 · 归档/新名字.md')
  await open()
  await note('乙/README.md').waitFor()
  await page.evaluate(() => window.peer.files.甲.folders.push('外部变更'))
  await title('项目 · 甲').click({ button: 'right' })
  await page.getByRole('menuitem', { name: '重新读取项目' }).click()
  await title('外部变更').waitFor()
  assert.equal(await active(), '乙/README.md')
  assert.equal((await calls()).at(-1), '甲')
  await page.evaluate(() => {
    window.peer.fail = true
  })
  await refresh()
  await $('.notice').filter({ hasText: '没有权限' }).waitFor()
  assert.equal(await active(), '乙/README.md')
  await page.evaluate(() => {
    window.peer.fail = false
  })
  await open()
  await $('.empty-project').waitFor()
  await page.evaluate(() => {
    window.peer.files.空.notes = [{ path: '新目录/首篇.md', raw: '# 第一篇', version: '1' }]
    window.peer.files.空.folders = ['新目录']
    window.dispatchEvent(new CustomEvent('paper-menu', { detail: 'refresh' }))
  })
  await note('空/新目录/首篇.md').waitFor()
  assert.equal(await active(), '空/新目录/首篇.md')
  await title('项目 · 空').click({ button: 'right' })
  await page.getByRole('menuitem', { name: '关闭项目' }).click()
  await note('空/新目录/首篇.md').waitFor({ state: 'detached' })
  const before = await calls()
  await signal('空')
  assert.deepEqual(await calls(), before)
  assert.deepEqual(errors, [])
  console.log(
    'Manual and automatic reread, rename, draft recovery, images, deletion, empty and background projects passed',
  )
} catch (e) {
  console.error(errors, await calls(), (await $('body').innerText()).slice(0, 450))
  await page.screenshot({ path: '/tmp/isle-refresh-error.png' })
  throw e
} finally {
  await browser.close()
}
