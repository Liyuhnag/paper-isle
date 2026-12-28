import assert from 'node:assert/strict'
import { chromium } from 'playwright'

const browser = await chromium.launch()
const page = await browser.newPage({ viewport: { width: 1360, height: 840 } })
page.setDefaultTimeout(3500)
const errors = []
page.on('pageerror', (e) => errors.push(e.message))
const title = (name) => page.getByTitle(name, { exact: true })
const root = page.locator('.workspace')
const editor = page.locator('.cm-content')
const left = page.getByRole('separator', { name: '项目栏宽度' })
const right = page.getByRole('separator', { name: 'Agent 栏宽度' })
const input = page.locator('.composer textarea')
const sizes = () =>
  root.evaluate((el) =>
    ['.library', 'main.writing:not(.settings-page)', '.agent-wrap'].map(
      (css) => el.querySelector(css)?.offsetWidth || 0,
    ),
  )
const viewport = async (width, height = 840) => {
  await page.setViewportSize({ width, height })
  await page.evaluate(
    () => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))),
  )
}
async function drag(handle, dx, cancel = false) {
  await handle.hover()
  const { x, y, width, height } = await handle.boundingBox()
  await page.mouse.down()
  await page.mouse.move(x + width / 2 + dx, y + height / 2, { steps: 6 })
  const during = await sizes()
  assert.equal(await handle.getAttribute('aria-valuenow'), String(during[handle === left ? 0 : 2]))
  assert(during[1] >= 400)
  if (cancel) await page.keyboard.press('Escape')
  await page.mouse.up()
  if (!cancel) assert.deepEqual(await sizes(), during)
}
try {
  const home = new URL('../index.html', import.meta.url)
  await page.goto(home.href)
  await editor.waitFor()
  const [library, body, agent] = await sizes()
  assert.equal(body + library + agent, 1360)
  await page.locator('.journal .level1').click()
  await page.keyboard.press('End')
  await page.keyboard.insertText(' 测试调宽')
  await input.fill('保留对话草稿')
  await drag(left, 70)
  assert.deepEqual(await sizes(), [library + 70, body - 70, agent])
  await drag(right, -92)
  const changed = [library + 70, body - 162, agent + 92]
  assert.deepEqual(await sizes(), changed)
  await drag(left, -40, true)
  assert.deepEqual(await sizes(), changed)
  assert.equal(await input.inputValue(), '保留对话草稿')
  assert.match(await editor.innerText(), /测试调宽/)
  await editor.focus()
  await page.keyboard.press('ControlOrMeta+z')
  assert.doesNotMatch(await editor.innerText(), /测试调宽/)
  await title('收起 Agent').click()
  assert.equal(await right.count(), 0)
  assert.equal((await sizes())[0], changed[0])
  await page.locator('.summon').click()
  assert.deepEqual(await sizes(), changed)
  await page.reload()
  await editor.waitFor()
  assert.deepEqual(await sizes(), changed)
  await viewport(940)
  const compact = await sizes()
  assert.equal(
    compact.reduce((a, b) => a + b),
    940,
  )
  assert(compact[1] >= 400 && compact[0] >= 196 && compact[2] >= 288)
  await viewport(1360)
  assert.deepEqual(await sizes(), changed)
  await right.press('ArrowLeft')
  assert.deepEqual(await sizes(), [changed[0], changed[1] - 12, changed[2] + 12])
  await right.press('End')
  assert.equal((await sizes())[1], 400)
  await right.dblclick()
  assert.deepEqual(await sizes(), [library + 70, body - 70, agent])
  await left.press('Home')
  assert.equal((await sizes())[0], 196)
  await left.press('Enter')
  assert.deepEqual(await sizes(), [library, body, agent])
  await title('收起侧栏').click()
  assert.equal(await left.count(), 0)
  await drag(right, 35)
  assert.deepEqual(await sizes(), [0, body + library + 35, agent - 35])
  await right.dblclick()
  await title('打开笔记侧栏').click()
  await page.goto(home.href + '?variant=C')
  await editor.waitFor()
  const outline = await sizes()
  const outlineBox = await page.locator('.library').boundingBox()
  const boundary = await left.boundingBox()
  assert.equal(boundary.x + boundary.width / 2, outlineBox.x)
  await drag(left, -60)
  assert.deepEqual(await sizes(), [outline[0] + 60, outline[1] - 60, 0])
  await page.locator('.summon').click()
  const triple = await sizes()
  await drag(right, -40)
  assert.deepEqual(await sizes(), [triple[0], triple[1] - 40, triple[2] + 40])
  await viewport(830)
  assert.equal(await right.count(), 0)
  await drag(left, 22)
  await viewport(390)
  assert.equal(await page.locator('.pane-divider').count(), 0)
  await page.locator('.summon').click()
  assert.equal(await page.locator('.pane-divider').count(), 0)
  assert.deepEqual(errors, [])
  console.log('Pane drag, cancellation, keyboard, restore, editing, narrow screens and outline layout passed')
} catch (e) {
  console.error(errors, await sizes())
  await page.screenshot({ path: '/tmp/isle-pane-failure.png' })
  throw e
} finally {
  await browser.close()
}
