import assert from 'node:assert/strict'
import { mkdtemp, mkdir, writeFile, readFile, rm } from 'node:fs/promises'
import { join } from 'node:path'
import { tmpdir } from 'node:os'
import { chromium } from 'playwright'

const browser = await chromium.launch()
const page = await browser.newPage({ viewport: { width: 1280, height: 800 } })
const root = await mkdtemp(join(tmpdir(), 'isle-test-'))
const dir = join(root, '写作项目')
const errors = []
page.on('pageerror', (error) => errors.push(error))
page.setDefaultTimeout(2800)
const title = (label) => page.getByTitle(label, { exact: true })
const openProject = page.getByRole('button', { name: '打开本地项目', exact: true })
async function openDirectory(path) {
  const picker = page.waitForEvent('filechooser')
  await openProject.click()
  await (await picker).setFiles(path)
}
const keys = (key) => page.keyboard.press(key)
const body = page.locator('.cm-content')
const activeFile = page.locator('.file.active')
const project = (name) => title('项目 · ' + name).click()
const screenshot = async (label) => page.screenshot({ path: '/tmp/isle-' + label + '.png' })
async function createInRoot(action) {
  await page.locator('.project-row.current .project-switch').click({ button: 'right' })
  await page.getByRole('menuitem', { name: action }).click()
}
const create = async (name, folder) => {
  if (folder !== undefined) {
    await page.getByRole('combobox', { name: '所在目录' }).click()
    await page.getByRole('option', { name: folder || '根目录', exact: true }).click()
  }
  await page.locator('.dialog input').fill(name)
  await keys('Enter')
  await page.locator('.dialog').waitFor({ state: 'hidden' })
}
try {
  await page.goto(new URL('../index.html', import.meta.url).href)
  await page.locator('.journal-cover').waitFor()
  assert.equal(await page.locator('.project-row').count(), 3)
  assert.equal(await page.getByRole('button', { name: '新建项目' }).count(), 0)
  assert.equal(await openProject.innerText(), '')
  assert(await openProject.locator('svg').isVisible())
  await title('旅行手记/行程计划/京都散步地图.md').click()
  await page.locator('.level1').click()
  await keys('End')
  await page.keyboard.insertText(' 临时改动')
  await project('纸屿设计')
  assert.match(await body.innerText(), /京都散步地图 临时改动/)
  await title('纸屿设计/产品文档/产品设计思考.md').click()
  assert.match(await body.innerText(), /产品设计思考/)
  assert(await title('后退').isDisabled())
  await page.locator('.finder').click()
  await page.locator('.dialog input').fill('京都')
  assert.equal(await page.locator('.results button').count(), 0)
  await keys('Escape')
  await title('引用笔记').click()
  assert(!/京都/.test(await page.locator('.ref-list').innerText()))
  await page.locator('.assistant .dismiss').click()
  await title('旅行手记/行程计划/京都散步地图.md').click()
  assert.match(await body.innerText(), /京都散步地图 临时改动/)
  await title('后退').click()
  assert.match(await body.innerText(), /山野漫游计划/)
  await title('前进').click()
  await title('旅行手记/README.md').click()
  await title('纸屿设计/README.md').click()
  assert.match(await body.innerText(), /纸屿设计/)
  await screenshot('projects')
  // An existing directory can have no supported files yet.
  const book = join(root, '新书')
  await mkdir(book)
  await writeFile(join(book, 'info.txt'), 'ignored')
  await openDirectory(book)
  await page.locator('.empty-project').waitFor()
  assert((await page.locator('.project-row.current .project-name').boundingBox()).width > 20)
  await createInRoot('新建文件夹')
  await create('第一卷')
  await createInRoot('新建文件夹')
  await create('第一章', '第一卷')
  await createInRoot('新建笔记')
  await create('初稿.md', '第一卷/第一章')
  assert.equal(await activeFile.getAttribute('title'), '新书/第一卷/第一章/初稿.md')
  assert(await title('后退').isDisabled())
  await createInRoot('新建笔记')
  await create('初稿', '')
  assert.equal(await activeFile.getAttribute('title'), '新书/初稿.md')
  await title('后退').click()
  assert.equal(await activeFile.getAttribute('title'), '新书/第一卷/第一章/初稿.md')
  await screenshot('local-notes')

  const data = {
    'README.md': '# 本地项目\n\n![项目图片](山谷.webp)',
    '小说/第一卷/初稿.md': '# 第一卷初稿\r\n\r\n月亮升起。',
    '小说/第二卷/初稿.md': '# 第二卷初稿\n\n夕阳西下。',
    '资料/笔记.MARKDOWN': '# 电子书',
    '.git/internal.md': '# 忽略',
    'node_modules/dep/README.md': '# 忽略',
    'other.txt': 'ignored',
  }
  for (const [path, content] of Object.entries(data)) {
    await mkdir(join(dir, path, '..'), { recursive: true })
    await writeFile(join(dir, path), content)
  }
  await openDirectory(dir)
  await page.locator('.project-row.current').filter({ hasText: '写作项目' }).waitFor()
  assert.match(await body.innerText(), /本地项目/)
  assert.equal(await page.locator('.journal-cover').count(), 0)
  assert((await page.locator('.project-row.current .project-name').boundingBox()).width > 20)
  await page.locator('.finder').click()
  assert.equal(await page.locator('.results button').count(), 4)
  await page.locator('.dialog input').fill('月亮')
  await keys('Enter')
  assert.equal(await activeFile.getAttribute('title'), '写作项目/小说/第一卷/初稿.md')
  await page.locator('.level1').click()
  await keys('End')
  await page.keyboard.insertText('@agent')
  await page.getByRole('option', { name: '询问 Agent' }).click()
  await page.locator('.pin-sample').click()
  assert.match(
    await page.locator('.target-preview').innerText(),
    /项目「写作项目」中的文稿「小说\/第一卷\/初稿.md」/,
  )
  await title('关闭预览').click()
  await page.locator('.level1').click()
  await keys('End')
  await page.keyboard.insertText(' 本地改动')
  const download = page.waitForEvent('download')
  await keys('ControlOrMeta+s')
  const file = await download
  assert.equal(file.suggestedFilename(), '初稿.md')
  assert.match(await readFile(await file.path(), 'utf8'), /本地改动/)
  assert.equal(await readFile(join(dir, '小说/第一卷/初稿.md'), 'utf8'), data['小说/第一卷/初稿.md'])
  await page.locator('.finder').click()
  await page.locator('.dialog input').fill('第二卷/初稿')
  await keys('Enter')
  assert.match(await body.innerText(), /夕阳西下/)
  assert.equal(await page.locator('.pinned-context').count(), 0)
  await screenshot('imported')
  await page
    .locator('.project')
    .filter({ has: page.locator('.project-row.current') })
    .getByTitle('资料', { exact: true })
    .click()
  await title('写作项目/资料/笔记.MARKDOWN').click({ button: 'right' })
  await page.getByRole('menuitem', { name: '重命名' }).click()
  await page.locator('#entry-name').fill('新笔记')
  await keys('Enter')
  await title('写作项目/资料/新笔记.MARKDOWN').click({ button: 'right' })
  await page.getByRole('menuitem', { name: '删除' }).click()
  await page.getByRole('dialog').getByRole('button', { name: '删除' }).click()
  assert.equal(await title('写作项目/资料/新笔记.MARKDOWN').count(), 0)
  assert.equal(await readFile(join(dir, '资料/笔记.MARKDOWN'), 'utf8'), data['资料/笔记.MARKDOWN'])

  await page.setViewportSize({ width: 390, height: 844 })
  await title('打开笔记侧栏').click()
  await project('新书')
  assert.match(await body.innerText(), /夕阳西下/)
  await project('新书')
  await title('新书/第一卷/第一章/初稿.md').click()
  assert(await page.locator('.library').isVisible())
  assert.equal(await page.locator('.path').getAttribute('title'), '新书/第一卷/第一章/初稿.md')
  assert.deepEqual(errors, [])
  console.log('Project navigation, creation, scope, local read and export passed')
} catch (error) {
  await screenshot('projects-error')
  console.log(errors)
  throw error
} finally {
  await browser.close()
  await rm(root, { recursive: true, force: true })
}
