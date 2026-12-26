import assert from 'node:assert/strict'
import { mkdtemp, mkdir, readFile, writeFile, rm } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { chromium } from 'playwright'

const browser = await chromium.launch()
const page = await browser.newPage({ viewport: { width: 1280, height: 800 } })
page.setDefaultTimeout(3000)
const errors = []
page.on('pageerror', (e) => errors.push(e))
const temp = await mkdtemp(join(tmpdir(), 'isle-close-'))
const local = join(temp, '本地项目')
const title = (name) => page.getByTitle(name, { exact: true }).and(page.locator('button'))
const project = (name) => title('项目 · ' + name)
const command = (name) => page.getByRole('menuitem', { name, exact: true })
const path = () => page.locator('.path').getAttribute('title')
const order = () => page.locator('.project-name').allTextContents()
const press = (key) => page.keyboard.press(key)
async function close(name) {
  await project(name).click({ button: 'right' })
  await command('关闭项目').click()
  assert.equal(await project(name).count(), 0)
  assert(await page.locator('.library').isVisible())
}
async function undo() {
  await page.getByRole('status').getByRole('button', { name: '撤销' }).click()
}
async function reopen() {
  await title('更多操作').click()
  await command('重新打开上个项目').click()
}
async function openDirectory(trigger) {
  const chooser = page.waitForEvent('filechooser')
  await trigger.click()
  await (await chooser).setFiles(local)
  await project('本地项目').waitFor()
}

try {
  await page.goto(new URL('../index.html', import.meta.url).href)
  await project('旅行手记').waitFor()
  const initial = await path()
  for (const item of [title('行程计划'), title(initial)]) {
    await item.click({ button: 'right' })
    assert.equal(await command('关闭项目').count(), 0)
    await press('Escape')
  }
  // Closing a background project never remounts the active editor or loses its Agent draft.
  const draft = page.getByLabel('发给 Agent 的消息')
  await draft.fill('尚未发送')
  await close('纸屿设计')
  assert.equal(await path(), initial)
  assert.equal(await draft.inputValue(), '尚未发送')
  assert.deepEqual(await order(), ['旅行手记', '个人笔记'])
  await undo()
  assert.deepEqual(await order(), ['旅行手记', '纸屿设计', '个人笔记'])
  assert.equal(await path(), initial)
  assert.equal(await draft.inputValue(), '尚未发送')
  assert.equal(await project('纸屿设计').getAttribute('aria-expanded'), 'false')

  await title('旅行手记/行程计划/京都散步地图.md').click()
  await page.locator('.level1').click()
  await press('End')
  await page.keyboard.insertText(' 本页改动')
  await project('纸屿设计').click()
  await title('纸屿设计/README.md').click()
  await title('旅行手记/行程计划/京都散步地图.md').click()
  await project('旅行手记').focus()
  await press('Shift+F10')
  await press('End')
  assert(await command('关闭项目').evaluate((el) => el === document.activeElement))
  await press('Enter')
  assert.equal(await path(), '纸屿设计/README.md')
  await undo()
  assert.match(await page.locator('.level1').innerText(), /本页改动/)
  await title('后退').click()
  assert.equal(await path(), initial)
  await title('前进').click()
  assert.match(await page.locator('.level1').innerText(), /本页改动/)
  await close('旅行手记')
  await close('纸屿设计')
  assert.equal(await page.locator('.cm-content').count(), 0)
  assert(await page.locator('.empty-project').isVisible())
  await project('个人笔记').hover()
  await title('个人笔记的操作').click()
  await command('关闭项目').click()
  assert.deepEqual(await order(), [])
  assert(await page.locator('.no-project').isVisible())
  assert(await page.locator('.finder').isDisabled())
  await press('ControlOrMeta+k')
  assert.equal(await page.getByRole('dialog').count(), 0)
  await title('更多操作').click()
  assert.equal(await command('新建笔记').count(), 0)
  await command('显示设置').click()
  await press('Escape')
  await undo()
  assert.deepEqual(await order(), ['个人笔记'])
  await reopen()
  assert.equal(await path(), '纸屿设计/README.md')
  await reopen()
  assert.match(await page.locator('.level1').innerText(), /本页改动/)

  for (const name of await order()) await close(name)
  await mkdir(local)
  await writeFile(join(local, '项目.md'), '# 原文')
  await openDirectory(page.getByRole('button', { name: '选择文件夹' }))
  await page.locator('.level1').click()
  await press('End')
  await page.keyboard.insertText(' 修改')
  await close('本地项目')
  await openDirectory(title('打开本地项目'))
  assert.equal(await page.locator('.level1').innerText(), '原文')
  await reopen()
  assert.equal(await path(), '本地项目 (2)/项目.md')
  assert.match(await page.locator('.level1').innerText(), /修改/)
  assert.equal(await readFile(join(local, '项目.md'), 'utf8'), '# 原文')
  await page.setViewportSize({ width: 390, height: 510 })
  await title('打开笔记侧栏').click()
  await close('本地项目 (2)')
  await close('本地项目')
  await undo()
  assert.equal(await path(), '本地项目/项目.md')
  assert.deepEqual(errors, [])
  console.log('Project-only close, keyboard, undo, last project, local reopen and mobile sidebar passed')
} catch (error) {
  console.log(errors)
  await page.screenshot({ path: '/tmp/isle-project-error.png' })
  throw error
} finally {
  await browser.close()
  await rm(temp, { recursive: true, force: true })
}
