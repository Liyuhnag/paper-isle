import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { chromium } from 'playwright'

const browser = await chromium.launch()
const page = await browser.newPage({ viewport: { width: 1320, height: 900 } })
page.setDefaultTimeout(2800)
const errors = []
page.on('pageerror', (error) => errors.push(error))
const editor = page.locator('.cm-content')
const menu = page.getByRole('menu', { name: '表格操作' })
const item = (name) => menu.getByRole('menuitem', { name, exact: true })
const table = page.locator('.md-table')
const rows = table.locator('tr')
const row = (r) => rows.nth(r).locator('th, td')
const cell = (r, c) => row(r).nth(c)
const press = (key) => page.keyboard.press(key)
const type = (text) => page.keyboard.insertText(text)
const focused = (r, c) => cell(r, c).evaluate((el) => document.activeElement === el)
async function edit(text) {
  await editor.focus()
  await press('ControlOrMeta+a')
  await type(text)
  await table.first().waitFor()
}
async function contents() {
  const download = page.waitForEvent('download')
  await press('ControlOrMeta+s')
  return readFile(await (await download).path(), 'utf8')
}
async function open(r, c) {
  await cell(r, c).click({ button: 'right' })
  await menu.waitFor()
  assert(await cell(r, c).evaluate((el) => el.classList.contains('menu-target')))
}
async function choose(label) {
  await item(label).click()
  await menu.waitFor({ state: 'hidden' })
  assert.equal(await table.locator('[data-preview], .menu-target').count(), 0)
}
try {
  await page.goto(new URL('../index.html', import.meta.url).href)
  const source = '# 标题\n\n甲 | 乙 | 丙\n:--- | :---: | ---:\n**山\\|水** | [小路](path) | 12\n短行\n\n正文'
  await edit(source)
  await page.locator('.cm-line.level1').click()
  await press('End')
  await type('变长')
  const original = source.replace('标题', '标题变长')

  await open(1, 1)
  await item('在下方插入行').hover()
  assert.equal(await table.locator('[data-preview=below]').count(), 3)
  await choose('在下方插入行')
  assert(await focused(2, 1))
  assert.deepEqual(await row(2).allTextContents(), ['', '', ''])
  await type('新内容')
  assert.equal(await contents(), original.replace('\n短行', '\n|  | 新内容 |  |\n短行'))
  await press('ControlOrMeta+z')
  assert(await focused(2, 1))
  assert.equal(await cell(2, 1).textContent(), '')
  await press('ControlOrMeta+z')
  assert.equal(await contents(), original)
  await press('ControlOrMeta+Shift+KeyZ')
  assert.equal(await rows.count(), 4)
  await open(2, 0)
  await choose('删除行')
  assert.equal(await contents(), original)
  await open(1, 2)
  await choose('在上方插入行')
  assert(await focused(1, 2))
  assert.equal(await cell(2, 0).textContent(), '山|水')
  await press('ControlOrMeta+z')

  await open(0, 0)
  assert(await item('在上方插入行').isDisabled())
  assert(await item('删除行').isDisabled())
  await press('Escape')
  assert(await focused(0, 0))
  await press('Shift+F10')
  await menu.waitFor()
  await press('Home')
  await press('Enter')
  assert(await focused(1, 0))
  await press('ControlOrMeta+z')

  await open(1, 0)
  await choose('在右侧插入列')
  assert(await focused(1, 1))
  await type('木桥')
  assert.deepEqual(await row(0).allTextContents(), ['甲', '', '乙', '丙'])
  assert.deepEqual(await row(1).allTextContents(), ['山|水', '木桥', '小路', '12'])
  assert.deepEqual(await row(2).allTextContents(), ['短行', '', '', ''])
  assert.deepEqual(await row(0).evaluateAll((cells) => cells.map((el) => el.style.textAlign)), [
    'left',
    'left',
    'center',
    'right',
  ])
  assert.match(await contents(), /\*\*山\\\|水\*\* \| 木桥 \| \[小路\]\(path\) \| 12/)
  await open(2, 1)
  await item('删除列').hover()
  assert.equal(await table.locator('[data-preview=deleteColumn]').count(), 3)
  await choose('删除列')
  assert.deepEqual(await row(1).allTextContents(), ['山|水', '小路', '12'])
  await open(0, 0)
  await choose('在左侧插入列')
  assert(await focused(0, 0))
  await type('序号')
  assert.deepEqual(await row(0).allTextContents(), ['序号', '甲', '乙', '丙'])

  await edit('| 项目 | 里程 |\n| --- | ---: |\n| A | 10 |')
  await open(1, 0)
  await choose('删除列')
  assert.equal(await contents(), '| 里程 |\n| ---: |\n| 10 |')
  await open(1, 0)
  assert(await item('删除列').isDisabled())
  await choose('删除行')
  assert.equal(await rows.count(), 1)
  assert(await focused(0, 0))
  await open(0, 0)
  await choose('在下方插入行')
  await type('22')
  assert.equal(await contents(), '| 里程 |\n| ---: |\n| 22 |')
  await open(1, 0)
  await press('ControlOrMeta+k')
  await page.getByRole('dialog').waitFor()
  assert.equal(await menu.count(), 0)
  await press('Escape')

  await page.setViewportSize({ width: 360, height: 620 })
  await page.locator('.agent-wrap:not(.hidden)').waitFor({ state: 'hidden' })
  await edit('# 宽表\n\nA|B|C|D|E|F|G|H\n---|---|---|---|---|---|---|---\n1|2|3|4|5|6|7|8\n\n下文')
  await open(1, 7)
  const box = await menu.boundingBox()
  assert(box.x >= 0 && box.y >= 0 && box.x + box.width <= 360 && box.y + box.height <= 620)
  await choose('在右侧插入列')
  assert(await focused(1, 8))
  await type('末列')
  assert.equal(await cell(1, 8).textContent(), '末列')
  await open(1, 8)
  await page.locator('.level1').click()
  await menu.waitFor({ state: 'hidden' })
  assert.deepEqual(errors, [])
  console.log(
    'Table context menu, focus, history, Markdown round-trip, header, single column and narrow layouts passed',
  )
} catch (error) {
  console.log(errors)
  await page.screenshot({ path: '/tmp/isle-table-menu-error.png' })
  throw error
} finally {
  await browser.close()
}
