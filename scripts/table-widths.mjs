import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { chromium } from 'playwright'

const browser = await chromium.launch()
const page = await browser.newPage({ viewport: { width: 1360, height: 930 } })
page.setDefaultTimeout(2800)
const errors = []
page.on('pageerror', (error) => errors.push(error))
const title = (name) => page.getByTitle(name, { exact: true })
const table = page.locator('.md-table').first()
const handle = (i) => page.getByRole('separator', { name: '调整第 ' + (i + 1) + ' 列宽度' }).first()
const press = (key) => page.keyboard.press(key)
const sizes = (selector = 'th') =>
  table.locator(selector).evaluateAll((cells) => cells.map((cell) => cell.offsetWidth))
const layout = () => table.evaluate((el) => getComputedStyle(el).tableLayout)

async function drag(index, delta, cancel = false) {
  const divider = handle(index)
  await divider.hover()
  assert.equal(await divider.evaluate((el) => getComputedStyle(el).cursor), 'col-resize')
  const { x, y, width, height } = await divider.boundingBox()
  await page.mouse.down()
  await page.mouse.move(x + width / 2 + delta, y + height / 2, { steps: 5 })
  const during = await sizes()
  assert.equal(await divider.getAttribute('aria-valuenow'), String(during[index]))
  assert.deepEqual(await sizes('tbody tr:first-child td'), during)
  if (cancel) await press('Escape')
  await page.mouse.up()
  if (!cancel) assert.deepEqual(await sizes(), during)
}
async function action(name) {
  await table.locator('td').nth(1).click({ button: 'right' })
  await page.getByRole('menuitem', { name, exact: true }).click()
}
try {
  await page.goto(new URL('../index.html', import.meta.url).href)
  await title('项目 · 个人笔记').click()
  const sample = title('个人笔记/Markdown 排版示例.md')
  await sample.click()
  await table.waitFor()
  const auto = await sizes()
  assert.equal(await layout(), 'auto')
  await drag(0, 38)
  const manual = await sizes()
  assert(Math.abs(manual[0] - auto[0] - 38) <= 1)
  assert(Math.abs(manual[1] - auto[1] + 38) <= 1)
  assert.equal(await layout(), 'fixed')
  await press('ControlOrMeta+z')
  assert.deepEqual(await sizes(), auto)
  await press('ControlOrMeta+Shift+KeyZ')
  assert.deepEqual(await sizes(), manual)
  await drag(1, -15, true)
  assert.deepEqual(await sizes(), manual)
  await press('ArrowRight')
  assert.equal((await sizes())[1], manual[1] + 8)
  await press('ControlOrMeta+z')
  assert.deepEqual(await sizes(), manual)
  const download = page.waitForEvent('download')
  await press('ControlOrMeta+s')
  assert.equal(
    await readFile(await (await download).path(), 'utf8'),
    await readFile(new URL('../assets/Markdown 排版示例.md', import.meta.url), 'utf8'),
  )

  await title('Markdown 源码').click()
  assert.equal(await handle(0).count(), 0)
  await title('即时渲染').click()
  assert.deepEqual(await sizes(), manual)
  await table.locator('th').first().click()
  await press('ControlOrMeta+a')
  await page.keyboard.insertText('调整第一列标题的长度')
  await page.locator('.level1').first().click()
  await press('End')
  await page.keyboard.insertText(' · 春日')
  await title('个人笔记/读书笔记/瓦尔登湖.md').click()
  await sample.click()
  assert.deepEqual(await sizes(), manual)
  await action('在下方插入行')
  assert.deepEqual(await sizes(), manual)
  await action('在左侧插入列')
  const added = await sizes()
  assert.equal(added.length, 5)
  added.splice(1, 1)
  assert.deepEqual(added, manual)
  await action('删除列')
  assert.deepEqual(await sizes(), manual)
  await press('ControlOrMeta+z')
  assert.equal((await sizes()).length, 5)
  await press('ControlOrMeta+z')
  assert.deepEqual(await sizes(), manual)
  await handle(0).dblclick()
  assert.equal(await layout(), 'auto')
  await press('ControlOrMeta+z')
  assert.deepEqual(await sizes(), manual)

  await title('收起 Agent').click()
  await title('收起侧栏').click()
  await page.setViewportSize({ width: 375, height: 780 })
  await drag(0, -300)
  assert.equal((await sizes())[0], 64)
  const before = await sizes()
  await drag(3, 28)
  assert.equal((await sizes())[3], before[3] + 28)
  assert(await page.locator('.md-table-scroll').evaluate((el) => el.scrollWidth > el.clientWidth))
  assert(await page.locator('.cm-scroller').evaluate((el) => el.scrollWidth <= el.clientWidth + 1))
  assert.deepEqual(errors, [])
  console.log(
    'Column drag, cancel, keyboard, history, reset, note switching, structural edits, export and narrow layouts passed',
  )
} catch (error) {
  console.log(errors)
  await page.screenshot({ path: '/tmp/isle-table-widths-error.png' })
  throw error
} finally {
  await browser.close()
}
