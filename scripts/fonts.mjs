import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { parse } from 'node:path'
import { chromium } from 'playwright'

const browser = await chromium.launch()
const page = await browser.newPage({ viewport: { width: 1280, height: 840 } })
page.setDefaultTimeout(5000)
const file = new URL('../index.html', import.meta.url).href
const errors = []
page.on('pageerror', (e) => errors.push(e))
page.on('request', (r) => {
  if (/^https?:/.test(r.url())) errors.push(r.url())
})
const button = (name) => page.getByRole('button', { name, exact: true })
const font = page.locator('.font-actions .type-trigger')
const input = page.getByLabel('选择字体文件')
const theme = page.locator('.theme-actions .type-trigger')
const choose = (name) => page.getByRole('menuitemradio', { name, exact: true }).click()
const preview = page.locator('.type-preview')
const editor = page.locator('.journal .cm-scroller')
const family = (loc) => loc.evaluate((e) => getComputedStyle(e).fontFamily)
const color = (loc) => loc.evaluate((e) => getComputedStyle(e).color)
const loaded = () =>
  page.waitForFunction(() =>
    [...document.fonts].some((f) => f.family.includes('paper-isle-local-') && f.status === 'loaded'),
  )
async function remove() {
  await font.click()
  await page.getByRole('menuitem', { name: '移除此字体' }).click()
  await font.filter({ hasText: '霞鹜文楷' }).waitFor()
}
try {
  await page.goto(file)
  await button('设置').click()
  assert.equal(await theme.innerText(), '紫藤')
  assert.equal(await color(preview.locator('.level1')), 'rgb(101, 64, 184)')
  assert.equal(await color(preview.locator('.level2')), 'rgb(101, 64, 184)')
  await button('深色').click()
  assert.equal(await color(preview.locator('.level1')), 'rgb(201, 178, 255)')
  await button('浅色').click()
  const open = page.waitForEvent('filechooser')
  await button('导入本地字体').click()
  const bytes = await readFile('assets/fonts/LXGWWenKai-preview.woff2')
  const fixture = { name: '山野手记.woff2', mimeType: 'font/woff2', buffer: bytes }
  await (await open).setFiles(fixture)
  await font.filter({ hasText: '山野手记' }).waitFor()
  await loaded()
  assert.match(await family(preview), /paper-isle-local-/)
  await input.setInputFiles({ ...fixture, name: 'broken.ttf', buffer: Buffer.from('not a font') })
  await page.getByRole('alert').filter({ hasText: '无法读取' }).waitFor()
  assert.equal(await font.innerText(), '山野手记')
  await input.setInputFiles({ ...fixture, name: 'notes.txt' })
  await page.getByRole('alert').filter({ hasText: '请选择' }).waitFor()
  assert.equal(await font.innerText(), '山野手记')
  await input.setInputFiles(fixture)
  await font.filter({ hasText: '山野手记 (2)' }).waitFor()
  await remove()
  await font.click()
  await choose('山野手记')
  await theme.click()
  await choose('墨色')
  assert.equal(await font.innerText(), '山野手记')
  await button('返回文稿').click()
  assert.match(await family(editor), /paper-isle-local-/)
  assert.doesNotMatch(await family(page.locator('.path')), /paper-isle-local-/)
  await page.reload()
  await loaded()
  assert.match(await family(editor), /paper-isle-local-/)
  await button('设置').click()
  assert.equal(await theme.innerText(), '墨色')
  assert.equal(await font.innerText(), '山野手记')
  await button('恢复默认').click()
  assert.equal(await theme.innerText(), '紫藤')
  assert.equal(await font.innerText(), '霞鹜文楷')
  await font.click()
  await choose('山野手记')
  await remove()
  await page.reload()
  await button('设置').click()
  await font.click()
  assert.equal(await page.getByRole('menuitemradio', { name: /山野手记/ }).count(), 0)
  await page.keyboard.press('Escape')
  for (const source of process.argv.slice(2)) {
    const { name, ext } = parse(source)
    await input.setInputFiles(source)
    await font.filter({ hasText: name }).waitFor()
    await loaded()
    await remove()
    console.log(ext, 'loaded and removed')
  }
  await page.addInitScript(() => Object.defineProperty(window, 'indexedDB', { value: undefined }))
  await page.reload()
  await button('设置').click()
  await input.setInputFiles(fixture)
  await font.filter({ hasText: '山野手记' }).waitFor()
  await page.getByText(/本机存储不可用/).waitFor()
  await loaded()
  await remove()
  assert.deepEqual(errors, [])
  console.log(
    'Purple type, local fonts, invalid input, duplicate names, persistence, reset and storage fallback passed',
  )
} catch (e) {
  console.log(errors)
  await page.screenshot({ path: '/tmp/isle-fonts-error.png' })
  throw e
} finally {
  await browser.close()
}
