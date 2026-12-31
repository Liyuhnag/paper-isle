// Exercise the desktop-only settings against an isolated, controllable Tauri peer.
import assert from 'node:assert/strict'
import { chromium } from 'playwright'

const browser = await chromium.launch()
const page = await browser.newPage({ viewport: { width: 980, height: 760 } })
page.setDefaultTimeout(6000)
const errors = []
page.on('pageerror', (e) => errors.push(e))
await page.addInitScript(() => {
  window.phone = { session: { phase: 'off' }, requests: [] }
  window.__TAURI_INTERNALS__ = {
    transformCallback: () => 1,
    async invoke(name, args) {
      const state = window.phone
      if (name === 'recent_projects') return []
      if (name === 'set_dirty') return
      if (name === 'open_project')
        return {
          id: 'one',
          name: '项目',
          preferenceKey: 'one',
          folders: [],
          images: ['private.png'],
          notes: [{ path: '文件夹/游记.md', version: 'v1', raw: '# 一篇游记' }],
        }
      if (name === 'copy_content') {
        state.copied = args.content.text
        return
      }
      if (name !== 'phone') throw Error('Unexpected IPC ' + name)
      const { request } = args
      state.requests.push(request)
      switch (request.action) {
        case 'start':
          state.session = { phase: 'invite', code: 'summer-island-mountain-book.001234', seconds: 258 }
          break
        case 'approve':
          if (request.check !== state.session.check) throw Error('check mismatch')
          state.session = { phase: 'paired', online: true }
          break
        case 'share':
          state.session.title = request.draft?.title
          break
        case 'stop':
          state.session = { phase: 'off' }
          break
      }
      return state.session
    },
  }
})
const button = (name) => page.getByRole('button', { name, exact: true })
try {
  await page.goto(new URL('../dist/desktop/index.html', import.meta.url).href)
  await button('打开本地项目').click()
  await page.locator('.cm-content').waitFor()
  await button('设置').click()
  await page.getByLabel('搜索设置').fill('扫码')
  await button('连接 iPhone').click()
  assert.equal(await page.evaluate(() => document.activeElement.id), 'settings-phone')
  await button('生成连接码').click()
  const qr = page.locator('.phone-invite > svg')
  await qr.waitFor()
  assert((await qr.locator('path').count()) >= 2)
  await button('复制连接码').click()
  assert.equal(await page.evaluate(() => window.phone.copied), 'summer-island-mountain-book.001234')
  for (const width of [680, 980]) {
    await page.setViewportSize({ width, height: 680 })
    assert(await page.locator('.settings-scroll').evaluate((el) => el.scrollWidth === el.clientWidth))
  }
  await page.evaluate(() => {
    window.phone.session = { phase: 'confirm', check: '0123', seconds: 240 }
  })
  await button('确认配对').waitFor()
  assert.equal(await qr.count(), 0)
  assert.equal(await page.locator('.phone-actions b').innerText(), '0123')
  await button('确认配对').click()
  await button('分享当前文稿').waitFor()
  assert(!(await page.evaluate(() => window.phone.requests.some((r) => r.action === 'share'))))
  await button('分享当前文稿').click()
  await button('停止分享').waitFor()
  assert.deepEqual(await page.evaluate(() => window.phone.requests.find((r) => r.action === 'share')), {
    action: 'share',
    draft: { title: '游记.md', text: '# 一篇游记' },
  })
  await button('返回文稿').click()
  await button('设置').click()
  await button('连接 iPhone').click()
  await button('停止分享').click()
  await button('撤销配对').click()
  await button('生成连接码').waitFor()
  assert.deepEqual(errors, [])
  console.log('iPhone settings, QR, explicit pairing, snapshot sharing and revocation passed')
} finally {
  await browser.close()
}
