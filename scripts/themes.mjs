import assert from 'node:assert/strict'
import { chromium } from 'playwright'
import { readFile } from 'node:fs/promises'

const browser = await chromium.launch()
const page = await browser.newPage({ viewport: { width: 1280, height: 880 } })
page.setDefaultTimeout(4000)
const errors = []
const requests = []
page.on('pageerror', (e) => errors.push(e))
page.on('request', (req) => {
  if (/^https?:/.test(req.url())) requests.push(req.url())
})
const button = (name) => page.getByRole('button', { name, exact: true })
const title = (name) => page.getByTitle(name, { exact: true }).and(page.locator('button'))
const theme = page.locator('.theme-actions .type-trigger')
const font = page.locator('.type-picker').last().locator('.type-trigger')
const pick = async (trigger, name) => {
  await trigger.click()
  await page.getByRole('menuitemradio', { name, exact: true }).click()
}
const upload = page.getByLabel('选择主题文件')
const load = (name, content) =>
  upload.setInputFiles({ name, mimeType: 'text/plain', buffer: Buffer.from(content) })
const css = (selector, key) =>
  page
    .locator(selector)
    .first()
    .evaluate((el, key) => getComputedStyle(el)[key], key)
const preview = '.type-preview'
const sample = preview + ' .level1'
const heading = '.journal .level1'
const choose = (name) => page.getByRole('menuitem', { name, exact: true }).click()
try {
  await page.goto(new URL('../index.html', import.meta.url).href)
  await page.locator(heading).first().waitFor()
  await page.evaluate(() => document.fonts.ready)
  assert(
    await page.evaluate(() =>
      [...document.fonts].some((f) => f.family.includes('LXGW WenKai') && f.status === 'loaded'),
    ),
  )
  assert.match(await css(heading, 'fontFamily'), /LXGW WenKai/)
  const chrome = await css('.path', 'fontFamily')
  await button('设置').click()
  const bold = preview + ' .StrongEmphasis'
  assert.equal(await css(bold, 'fontWeight'), '700')
  assert.equal(await css(bold, 'textDecorationLine'), 'none')
  assert.equal(await css(bold, 'backgroundImage'), 'none')
  const italic = preview + ' .Emphasis'
  const strike = preview + ' .Strikethrough'
  assert.equal(await css(italic, 'fontStyle'), 'italic')
  assert.equal(await css(strike, 'textDecorationLine'), 'line-through')
  const originalItalic = await css(italic, 'color')
  const originalLine = await css(strike, 'textDecorationColor')
  await theme.click()
  await page.keyboard.press('Escape')
  assert(await theme.isVisible())
  await pick(theme, '极简')
  assert.equal(await css(sample, 'textAlign'), 'left')
  assert.match(await css(sample, 'fontFamily'), /LXGW WenKai/)
  await pick(font, '系统默认')
  assert.doesNotMatch(await css(sample, 'fontFamily'), /LXGW WenKai/)
  await pick(theme, '书页')
  assert.equal(await css(preview, 'backgroundColor'), 'rgb(252, 250, 245)')
  await button('深色').click()
  assert.equal(await css(preview, 'backgroundColor'), 'rgb(38, 36, 34)')
  await button('浅色').click()
  await upload.setInputFiles('themes/mountain.json')
  await theme.filter({ hasText: '远山' }).waitFor()
  assert.notEqual(await css(italic, 'color'), originalItalic)
  assert.notEqual(await css(strike, 'textDecorationColor'), originalLine)
  assert.equal(await css(bold, 'color'), 'rgb(31, 51, 43)')
  assert.equal(await css(sample, 'color'), 'rgb(31, 51, 43)')
  assert.equal(await css(sample, 'textAlign'), 'center')
  await pick(theme, '书页')
  await theme.click()
  const download = page.waitForEvent('download')
  await choose('导出当前主题')
  const exported = JSON.parse(await readFile(await (await download).path(), 'utf8'))
  assert.equal(exported.name, '书页')
  await load('book.json', JSON.stringify(exported))
  await theme.filter({ hasText: '书页 (2)' }).waitFor()
  await load('broken.json', '{')
  await page.getByRole('alert').waitFor()
  assert.equal(await theme.innerText(), '书页 (2)')
  await load(
    'unsafe.json',
    JSON.stringify({ ...exported, light: { text: 'url(https://invalid.example/red)' } }),
  )
  await page.getByText(/主题格式有误/).waitFor()
  await load('empty.css', 'body { display:none; }')
  await page.getByText(/未找到可用/).waitFor()
  await load(
    '薄荷.json',
    JSON.stringify({
      'phycat-colors@@bg-color@@light': 'rgb(244, 253, 255)',
      'phycat-colors@@text-color@@light': '#192726',
      'phycat-headings@@h1-light-color': 'red',
    }),
  )
  await theme.filter({ hasText: '薄荷' }).waitFor()
  assert.equal(await css(preview, 'backgroundColor'), 'rgb(244, 253, 255)')
  assert.equal(await css(sample, 'color'), 'rgb(25, 39, 38)')
  assert.equal(await page.getByRole('alert').count(), 0)
  if (process.argv.includes('--upstream')) {
    for (const file of ['theme.css', 'mint.json']) {
      await upload.setInputFiles('dist/references/' + file)
      await theme.filter({ hasText: file === 'theme.css' ? '导入主题' : 'mint' }).waitFor()
      console.log(file, await css(preview, 'backgroundColor'), await css(sample, 'fontSize'))
      assert.equal(
        await css(preview, 'backgroundColor'),
        file === 'theme.css' ? 'rgb(255, 247, 250)' : 'rgb(244, 253, 255)',
      )
    }
  }
  await load(
    '手札.css',
    [
      'body { --h1-size:2.25em; --line-height-normal:1.8; --text-normal:#334455; display:none; background:url(https://invalid.example/image) }',
      '.theme-dark { --text-normal:#f0e0d0 }',
      '#write h2 { font-size: 24px; color: red }',
      '.settings-page { display:none!important }',
    ].join('\n'),
  )
  await theme.filter({ hasText: '手札' }).waitFor()
  assert.equal(await css(sample, 'color'), 'rgb(51, 68, 85)')
  assert.equal(await css(sample, 'fontSize'), '36px')
  assert.equal(await css(preview + ' .level2', 'fontSize'), '24px')
  await button('返回文稿').click()
  assert.equal(await css(heading, 'fontSize'), '36px')
  assert.equal(await css('.path', 'fontFamily'), chrome)
  await title('深色模式').click()
  assert.equal(await css(heading, 'color'), 'rgb(240, 224, 208)')
  await page.reload()
  await page.locator(heading).first().waitFor()
  assert.equal(await css(heading, 'fontSize'), '36px')
  assert.doesNotMatch(await css(heading, 'fontFamily'), /LXGW WenKai/)
  await button('设置').click()
  assert.equal(await theme.innerText(), '手札')
  await theme.click()
  await choose('移除此主题')
  assert.equal(await theme.innerText(), '紫藤')
  assert.equal(await font.innerText(), '系统默认')
  await button('恢复默认').click()
  assert.equal(await font.innerText(), '霞鹜文楷')
  await page.setViewportSize({ width: 320, height: 540 })
  await theme.click()
  assert.equal(await page.getByRole('menuitemradio', { name: '手札' }).count(), 0)
  assert.equal(await page.getByRole('menuitemradio', { name: '薄荷' }).count(), 1)
  assert(await page.locator('.settings-scroll').evaluate((e) => e.scrollWidth === e.clientWidth))
  await page.keyboard.press('Escape')
  await button('返回文稿').click()
  await title('Markdown 源码').click()
  assert.match(await css('.cm-content', 'fontFamily'), /monospace/)
  assert.deepEqual(requests, [])
  assert.deepEqual(errors, [])
  console.log(
    'Offline WenKai, typography, font independence, theme import, export, removal and persistence passed',
  )
} catch (e) {
  console.log(errors)
  await page.screenshot({ path: '/tmp/isle-themes-error.png' })
  throw e
} finally {
  await browser.close()
}
