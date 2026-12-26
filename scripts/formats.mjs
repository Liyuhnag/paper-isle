import assert from 'node:assert/strict'
import { mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { chromium } from 'playwright'

const browser = await chromium.launch()
const page = await browser.newPage({ viewport: { width: 1280, height: 800 } })
page.setDefaultTimeout(3400)
const errors = []
page.on('pageerror', (error) => errors.push(error))
const root = await mkdtemp(join(tmpdir(), 'isle-formats-'))
const dir = join(root, '本地配置')
const title = (name) => page.getByTitle(name, { exact: true }).and(page.locator('button'))
const button = (name) => page.getByRole('button', { name, exact: true })
const press = (key) => page.keyboard.press(key)
const editor = page.locator('.cm-content')
const input = page.locator('#entry-name')
const path = () => page.locator('.path').getAttribute('title')
const plan = '旅行手记/行程计划/'
async function action(name, item) {
  await title(name).click({ button: 'right' })
  await page.getByRole('menuitem', { name: item }).click()
}
async function submit(name) {
  await input.fill(name)
  await input.press('Enter')
  await input.waitFor({ state: 'hidden' })
}
async function checkDownload(name, expected) {
  const pending = page.waitForEvent('download')
  await press('ControlOrMeta+s')
  const download = await pending
  assert.equal(download.suggestedFilename(), name)
  assert.equal(await readFile(await download.path(), 'utf8'), expected)
}
async function search(text) {
  await page.locator('.finder').click()
  await page.locator('.dialog-search input').fill(text)
  await press('Enter')
}
try {
  await page.goto(new URL('../index.html', import.meta.url).href)
  await title(plan + '行程配置.yaml').click()
  assert.equal(await editor.getAttribute('aria-label'), 'YAML 源码')
  assert.equal(await page.locator('.syntax-key').first().innerText(), 'trip')
  assert.equal(await page.locator('.syntax-comment').count(), 1)
  assert(await page.locator('.cm-lineNumbers').isVisible())
  assert.equal(await page.locator('.heading, .journal-cover').count(), 0)
  await page.locator('.cm-foldGutter span:visible').first().click()
  await page.locator('.cm-foldPlaceholder').click()
  await editor.focus()
  await press('ControlOrMeta+a')
  await press('@')
  await page.getByRole('option', { name: '解释文件结构' }).click()
  await page.locator('.pin-sample').click()
  const selected = await page.locator('.target-preview').innerText()
  assert.match(selected, /【选区开始】# 湖边小屋/)
  assert.doesNotMatch(selected, /所在章节/)
  await title('关闭预览').click()
  await button('大纲').click()
  assert.deepEqual((await page.locator('.title-link').allTextContents()).slice(0, 3), [
    'trip',
    'name',
    'days',
  ])
  await button('gear').click()
  assert.match(await page.locator('.line-counter').innerText(), /第 18 行/)
  await button('项目').click()
  await title(plan + '路线地标.xml').click()
  assert.equal(await editor.getAttribute('aria-label'), 'XML 源码')
  assert.equal(await page.locator('.syntax-attribute').first().innerText(), 'name')
  await button('大纲').click()
  assert.deepEqual((await page.locator('.title-link').allTextContents()).slice(0, 3), [
    'route',
    'day',
    'stop',
  ])
  await button('项目').click()

  // Even from an open XML file, every new note is Markdown.
  await title('更多操作').click()
  await page.getByRole('menuitem', { name: '新建笔记' }).click()
  assert.equal(await page.locator('.extension').innerText(), '.md')
  assert.equal(await page.getByRole('group', { name: '文件类型' }).count(), 0)
  await submit('路线说明.md')
  assert.equal(await path(), plan + '路线说明.md')
  await checkDownload('路线说明.md', '# 路线说明\n\n')
  await action('行程计划', '新建笔记')
  for (const name of ['paths.yml', 'paths.YAML', 'paths.xml']) {
    await input.fill(name)
    await input.press('Enter')
    assert.match(await page.getByRole('alert').innerText(), /只能新建 Markdown/)
    assert.equal(await title(plan + name).count(), 0)
  }
  await submit('配置说明')
  assert.equal(await path(), plan + '配置说明.md')
  assert.equal(await editor.getAttribute('aria-label'), 'Markdown 正文')

  // Editing existing files still supports normal syntax and Agent context.
  await title(plan + '路线地标.xml').click()
  await editor.focus()
  await press('ControlOrMeta+a')
  await page.keyboard.type('<path id="1">/tmp</')
  assert.equal(await page.locator('.command-menu').count(), 0)
  await page.keyboard.type('path>')
  await checkDownload('路线地标.xml', '<path id="1">/tmp</path>')
  await title(plan + '行程配置.yaml').click()
  await action(plan + '行程配置.yaml', '重命名')
  await submit('paths.yml')
  await editor.focus()
  await press('ControlOrMeta+a')
  await page.keyboard.type('home: /')
  assert.equal(await page.locator('.command-menu').count(), 0)
  await page.keyboard.type('agent')
  assert.equal(await page.locator('.command-menu').count(), 0)
  for (let i = 0; i < 5; i++) await press('Backspace')
  await page.keyboard.type('tmp/agent')
  assert.equal(await page.locator('.command-menu').count(), 0)
  await press('Enter')
  await page.keyboard.type('@ag')
  assert(await page.locator('.command-menu').isVisible())
  await page.keyboard.type('ent')
  assert.equal(await page.locator('.command-rows .agent-command').count(), 3)
  await page.getByRole('option', { name: '询问 Agent' }).click()
  await page.locator('.pin-sample').click()
  const prompt = await page.locator('.target-preview').innerText()
  assert.match(prompt, /行程计划\/paths.yml/)
  assert.match(prompt, /YAML 源码的第 2 行，第 1 列/)
  assert.match(prompt, /home: \/tmp\/agent\n【插入点】/)
  await title('关闭预览').click()
  await checkDownload('paths.yml', 'home: /tmp/agent\n')

  await action(plan + 'paths.yml', '重命名')
  await submit('server')
  assert.equal(await path(), plan + 'server.yml')
  await action(plan + 'server.yml', '移动')
  await page.getByRole('option', { name: '旅行手记/根目录' }).click()
  await button('移动').click()
  assert.equal(await path(), '旅行手记/server.yml')
  await action('旅行手记/server.yml', '删除')
  await button('删除').click()
  await button('撤销').click()
  await checkDownload('server.yml', 'home: /tmp/agent\n')
  await title(plan + '山野漫游计划.md').click()
  await page.locator('.journal-cover').waitFor()
  assert.equal(await page.locator('.cm-lineNumbers').count(), 0)

  // Read the actual directory picker snapshot, including upper-case extensions.
  const data = {
    'README.md': '# 说明',
    'config.YML': '\ufeff# 不作为标题\r\nkey: 山间小屋\r\n',
    'details/site.YAML': 'enabled: true\n',
    'details/paths.XML': '<?xml version="1.0"?>\n<trip><lake id="3"/></trip>\n',
    '.private/skip.yaml': 'token: ignore',
    'node_modules/hidden.xml': '<x/>',
    'picture.svg': '<svg/>',
    'utf16.xml': Buffer.from('\ufeff<root/>', 'utf16le'),
  }
  for (const [path, content] of Object.entries(data)) {
    await mkdir(join(dir, path, '..'), { recursive: true })
    await writeFile(join(dir, path), content)
  }
  const picker = page.waitForEvent('filechooser')
  await title('打开本地项目').click()
  await (await picker).setFiles(dir)
  await title('本地配置/README.md').waitFor()
  assert.match(await page.getByRole('status').innerText(), /跳过 1 个非 UTF-8 文件/)
  assert.equal(await path(), '本地配置/README.md')
  await page.locator('.finder').click()
  assert.equal(await page.locator('.results button').count(), 4)
  await page.locator('.dialog-search input').fill('山间小屋')
  await press('Enter')
  assert.equal(await path(), '本地配置/config.YML')
  await checkDownload('config.YML', data['config.YML'])
  await editor.focus()
  await press('ControlOrMeta+Home')
  await press('End')
  await page.keyboard.insertText('！')
  await checkDownload('config.YML', data['config.YML'].replace('标题', '标题！'))
  assert.equal(await readFile(join(dir, 'config.YML'), 'utf8'), data['config.YML'])
  await search('site.yaml')
  assert.equal(await editor.getAttribute('aria-label'), 'YAML 源码')
  await search('paths.xml')
  assert.equal(await editor.getAttribute('aria-label'), 'XML 源码')
  await checkDownload('paths.XML', data['details/paths.XML'])
  assert.deepEqual(errors, [])
  console.log(
    'Markdown-only creation, YAML and XML highlighting, outlines, commands, file actions, import and downloads passed',
  )
} finally {
  await browser.close()
  await rm(root, { recursive: true, force: true })
}
