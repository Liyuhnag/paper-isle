import { chromium } from 'playwright'
import assert from 'node:assert/strict'
import { readFile, writeFile, mkdir, mkdtemp, rm, copyFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
const temp = await mkdtemp(join(tmpdir(), 'isle-media-'))
const dir = join(temp, '影像')
const browser = await chromium.launch()
const page = await browser.newPage({ viewport: { width: 1270, height: 880 } })
page.setDefaultTimeout(3800)
const editor = page.locator('main.writing:not(.settings-page) .cm-content')
const press = (key) => page.keyboard.press(key)
const type = (text) => page.keyboard.insertText(text)
const btn = (name) => page.getByRole('button', { name, exact: true })
const title = (name) => page.getByTitle(name, { exact: true }).and(page.locator('button'))
const link = (text) => editor.locator('[data-href]').filter({ hasText: text })
const action = (name) => title(name).click()
const shot = (id) => page.screenshot({ path: '/tmp/isle-rich-' + id + '.png' })
const tasks = editor.locator('.task input')
const errors = []
page.on('pageerror', (e) => {
  errors.push(e.message)
  console.log('Page error:', e.message.slice(0, 150))
})
page.on('request', (r) => {
  if (/^https?:/.test(r.url())) errors.push(r.url().slice(0, 80))
})
await page.addInitScript(() => {
  window.opened = []
  window.open = (...args) => window.opened.push(args)
})
async function contents() {
  const download = page.waitForEvent('download')
  await press('ControlOrMeta+s')
  return readFile(await (await download).path(), 'utf8')
}
async function replace(text) {
  await editor.focus()
  await press('ControlOrMeta+a')
  await type(text)
}
try {
  await page.goto(new URL('../index.html', import.meta.url).href)
  await action('项目 · 个人笔记')
  await action('个人笔记/列表与图文.md')
  const sample = await readFile('assets/列表与图文.md', 'utf8')
  assert.equal(await contents(), sample)
  assert.deepEqual(await editor.locator('.ordinal').allTextContents(), ['1', '1.1', '1.2', '2'])
  assert.deepEqual(
    await editor.locator('.list-bullet').evaluateAll((rows) => rows.map((e) => e.dataset.shape)),
    ['disc', 'ring', 'square', 'square', 'ring', 'disc'],
  )
  const rule = editor.locator('.rule')
  assert.match(await rule.evaluate((el) => getComputedStyle(el).backgroundImage), /linear-gradient/)
  await rule.click()
  assert.match(await editor.innerText(), /---/)
  await editor.locator('.level1').click()
  await tasks.nth(3).click()
  assert(
    await tasks
      .nth(3)
      .evaluate((box) =>
        box
          .getAnimations()
          .some((a) => a.effect.getKeyframes().some((frame) => frame.transform?.startsWith('scale('))),
      ),
  )
  assert.equal(await contents(), sample.replace('- [ ] 留出', '- [x] 留出'))
  assert.equal(await tasks.nth(3).isChecked(), true)
  await press('ControlOrMeta+z')
  assert.equal(await contents(), sample)
  await link('录音').hover()
  const preview = page.locator('.link-preview')
  await preview.waitFor()
  assert.match(await preview.innerText(), /林间|木桥/)
  await shot('link')
  await link('录音').click()
  await title('个人笔记/行内代码与引用.md').and(page.locator('.active')).waitFor()
  await action('后退')
  await link('器材').click()
  assert.match(await page.locator('.line-counter').textContent(), /第 16 行/)
  await link('摄影术语').hover()
  await preview.waitFor()
  assert.match(await preview.innerText(), /wikipedia/)
  await link('摄影术语').click()
  assert.deepEqual(
    await page.evaluate(() => window.opened.map((args) => [new URL(args[0]).host, args[1], args[2]])),
    [['zh.wikipedia.org', '_blank', 'noopener,noreferrer']],
  )
  await editor.locator('.picture-zoom').click()
  const modal = page.locator('.image-viewer')
  await modal.waitFor()
  await btn('放大').click()
  assert.equal(await modal.locator('output').innerText(), '125%')
  await btn('缩小').click()
  assert.equal(await modal.locator('output').innerText(), '100%')
  await press('Escape')
  assert.equal(await modal.count(), 0)
  assert.equal(await contents(), sample)
  console.log('Sample, nested tasks with undo, division, note and external navigation and zoom passed')
  await replace('段落正文\n/分割线')
  await page.getByRole('option', { name: '分割线', exact: true }).click()
  await rule.waitFor()
  assert.equal(await contents(), '段落正文\n\n---\n\n')
  await replace('***\n\n___\n\n[小节][id]\n\n小节\n====\n\n[id]: #小节\n')
  assert.equal(await rule.count(), 2)
  await link('小节').hover()
  await preview.waitFor()
  await btn('编辑链接').click()
  await editor.locator('.cm-line').filter({ hasText: '[小节][id]' }).waitFor()
  await press('ControlOrMeta+End')
  await link('小节').click()
  assert.match(await page.locator('.line-counter').textContent(), /第 7 行/)
  await replace('9. 九\n1. 十\n   1. 子项\n   1. 二\n\n正文')
  assert.deepEqual(await editor.locator('.ordinal').allTextContents(), ['9', '10', '10.1', '10.2'])
  await replace('- 第一行\n- 第二行')
  await press('Tab')
  assert.equal(await contents(), '- 第一行\n  - 第二行')
  await press('Shift+Tab')
  assert.equal(await contents(), '- 第一行\n- 第二行')
  await replace('- [x] 父任务\n  - [ ] 子任务')
  await press('Enter')
  await type('新任务')
  assert.match(await contents(), /\n  - \[ \] 新任务/)
  await mkdir(join(dir, '图 像'), { recursive: true })
  await mkdir(join(dir, '资料'))
  const file = join(dir, '图 像', '夏天.webp')
  await copyFile('assets/alpine.webp', file)
  const note =
    '# 图记\n\n![说明](../图%20像/夏天.webp "盛夏的湖泊")\n\n[跳转](../README.md#日落) · [无效](javascript:alert(1))\n\n![失效](lost.png)\n\n![远程](https://example.org/a.png)\n\n| 附录 |\n|---|\n| [第一章](../README.md) |\n'
  await writeFile(join(dir, '资料', '图记.md'), note)
  await writeFile(join(dir, 'README.md'), '# 旅途\n\n[前往图记](资料/图记.md)\n\n## 日落\n\n湖水被染成金色。')
  await page.getByLabel('选择本地项目目录').setInputFiles(dir)
  await link('前往图记').click()
  await editor.locator('.picture-zoom img').waitFor()
  await page.waitForFunction(() => document.querySelector('.picture-zoom img')?.naturalWidth > 0)
  assert.equal(await editor.locator('.picture-caption').innerText(), '盛夏的湖泊')
  assert.equal(await editor.locator('.md-picture.missing').count(), 2)
  await editor.locator('.picture-zoom').click()
  await modal.waitFor()
  const download = page.waitForEvent('download')
  await modal.getByRole('link', { name: '保存原图' }).click()
  const photo = await download
  assert.equal(photo.suggestedFilename(), '夏天.webp')
  assert.deepEqual(await readFile(await photo.path()), await readFile(file))
  await btn('关闭图片').click()
  await editor.locator('.picture-edit').first().click()
  await editor.locator('.cm-line').filter({ hasText: '![说明]' }).waitFor()
  assert.match(await editor.innerText(), /盛夏的湖泊"\)/)
  await action('Markdown 源码')
  assert.equal(await editor.locator('.md-picture,[data-href],.rule,.list-marker').count(), 0)
  await action('即时渲染')
  assert.equal(await contents(), note)
  await link('无效').click()
  assert.equal(await page.evaluate(() => window.opened.length), 1)
  await link('跳转').hover()
  await preview.waitFor()
  assert.match(await preview.innerText(), /湖水/)
  await link('跳转').click()
  await title('影像/README.md').and(page.locator('.active')).waitFor()
  assert.match(await page.locator('.line-counter').textContent(), /第 5 行/)
  await action('后退')
  await link('第一章').click()
  await title('影像/README.md').and(page.locator('.active')).waitFor()
  console.log(
    'Project-relative images, offline placeholders, source round trip, safe protocols, table links and cross-note anchors passed',
  )
  await replace('/图片')
  await page.getByRole('option', { name: '图片', exact: true }).click()
  await page.getByLabel('选择图片文件').setInputFiles(file)
  await page.getByLabel('图片说明', { exact: true }).fill('新图片')
  await btn('插入').click()
  await editor.locator('.picture-zoom img').waitFor()
  assert.match(await contents(), /!\[新图片\]\(images\/夏天\.webp\)/)
  await editor.focus()
  await page.evaluate(async () => {
    const blob = await fetch(document.querySelector('.picture-zoom img').src).then((r) => r.blob())
    for (const kind of ['paste', 'drop']) {
      const container = new DataTransfer()
      container.items.add(new File([blob], kind + '.webp', { type: 'image/webp' }))
      const target = document.querySelector('.cm-content')
      const options = { bubbles: true, cancelable: true, clipboardData: container, dataTransfer: container }
      target.dispatchEvent(
        kind === 'paste' ? new ClipboardEvent(kind, options) : new DragEvent(kind, options),
      )
      await new Promise((r) => requestAnimationFrame(r))
    }
  })
  assert.match(await contents(), /images\/image-\d{8}-\d{6}-[0-9a-f]{8}\.webp/)
  assert.match(await contents(), /images\/drop\.webp/)
  await action('深色模式')
  await action('收起 Agent')
  await action('收起侧栏')
  await page.setViewportSize({ width: 340, height: 730 })
  await replace(sample.replace('山谷.webp', 'images/夏天.webp'))
  await shot('mobile')
  assert(await editor.evaluate((el) => el.scrollWidth <= el.clientWidth + 1))
  assert.deepEqual(errors, [])
  console.log('Image dialog, paste, drop, dark mode and mobile wrapping passed')
} catch (e) {
  await shot('failure')
  console.log(errors)
  throw e
} finally {
  await browser.close()
  await rm(temp, { recursive: true, force: true })
}
