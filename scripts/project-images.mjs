import { chromium } from 'playwright'
import assert from 'node:assert/strict'
import { mkdtemp, mkdir, readdir, readFile, rm, writeFile, symlink } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createProjectFiles } from '../desktop/project-files.mjs'
import { createStorage } from '../desktop/object-storage.mjs'
import { imageLink, prepareImages } from '../src/project-images.js'

assert.equal(imageLink('', '湖 边.png'), 'images/湖%20边.png')
assert.equal(imageLink('日记/一月', '一.png'), '../../images/一.png')
assert.equal(imageLink('images/说明', '图.png'), '../图.png')
const existing = new Map([['images/夏天.png', true]])
assert.deepEqual(
  prepareImages(existing, [{ name: '夏天.png' }, { name: '夏天.png' }], false).map((i) => i.name),
  ['夏天-2.png', '夏天-3.png'],
)

const temp = await mkdtemp(join(tmpdir(), 'paper-isle-images-'))
const project = join(temp, '本地相册')
const sub = join(project, '日记', '一月')
const images = join(project, 'images')
const browser = await chromium.launch()
const page = await browser.newPage({ viewport: { width: 1320, height: 840 } })
page.setDefaultTimeout(4200)
const errors = []
page.on('pageerror', (error) => errors.push(error.message))
const editor = page.locator('main.writing .cm-content')
const press = (key) => page.keyboard.press(key)
const title = (name) => page.getByTitle(name, { exact: true }).and(page.locator('button'))
const vault = new Map()
let succeed = true
const checks = []
let finishCheck
let release
const hold = () =>
  new Promise((resolve) => {
    release = resolve
  })
const storage = createStorage({
  entry: async (root) => ({
    getPassword: () => vault.get(root),
    setPassword: (value) => vault.set(root, value),
  }),
  probe: async (config) => {
    checks.push(config)
    if (config.bucket === 'denied') throw Object.assign(Error('private response'), { status: 403 })
    if (config.bucket === 'delayed')
      await new Promise((resolve) => {
        finishCheck = resolve
      })
  },
  put: async () => {
    if (!succeed) throw Error('Offline')
    await hold()
  },
})
const local = createProjectFiles(() => project, storage)
const writes = []
// Exercise the actual host against a temporary project. Copy typed arrays across
// Playwright's JSON transport in both directions.
await page.exposeFunction('openForTest', async () => {
  const data = await local.openProject()
  return { ...data, entries: data.entries.map((e) => ({ ...e, bytes: [...e.bytes] })) }
})
await page.exposeFunction('writeForTest', async (id, name, data) => {
  const result = await local.writeImage(id, name, new Uint8Array(data))
  writes.push(name)
  return result
})
await page.exposeFunction('probeForTest', (id, config, keys) => local.testStorage(id, config, keys))
await page.exposeFunction('saveForTest', (id, config, keys) => local.saveStorage(id, config, keys))
await page.addInitScript(() => {
  window.paperIsleDesktop = {
    openProject: () => window.openForTest(),
    saveStorage: (...args) => window.saveForTest(...args),
    testStorage: (...args) => window.probeForTest(...args),
    writeImage: (id, name, bytes) => window.writeForTest(id, name, [...bytes]),
  }
})
async function open() {
  await page.goto(new URL('../index.html', import.meta.url).href)
  await title('打开本地项目').click()
  await title('本地相册/README.md').and(page.locator('.active')).waitFor()
}
async function paste(count = 1, dialog = false) {
  return page.evaluate(
    async ({ count, dialog }) => {
      const canvas = document.createElement('canvas')
      canvas.width = 140
      canvas.height = 64
      const ctx = canvas.getContext('2d')
      ctx.fillStyle = '#7954db'
      ctx.fillRect(0, 0, 140, 64)
      const blob = await new Promise((resolve) => canvas.toBlob(resolve, 'image/png'))
      const data = new DataTransfer()
      data.setData('text/plain', '剪贴板文字')
      for (let i = 0; i < count; i++) data.items.add(new File([blob], 'image.png', { type: 'image/png' }))
      const target = document.querySelector(
        dialog ? '.dialog-picture .pick-image' : 'main.writing .cm-content',
      )
      const accepted = target.dispatchEvent(
        new ClipboardEvent('paste', { bubbles: true, cancelable: true, clipboardData: data }),
      )
      if (accepted) throw Error('Paste fell through')
      return [...new Uint8Array(await blob.arrayBuffer())]
    },
    { count, dialog },
  )
}
async function text() {
  const file = page.waitForEvent('download')
  await press('ControlOrMeta+s')
  return readFile(await (await file).path(), 'utf8')
}
async function end() {
  await editor.focus()
  await press('ControlOrMeta+End')
}
try {
  await mkdir(sub, { recursive: true })
  await writeFile(join(project, 'README.md'), '# 相册\n\n')
  const nested = join(sub, '游记.md')
  await writeFile(nested, '# 游记\n\n')
  await open()
  assert(!(await readdir(project)).includes('images'))
  await end()
  const pixels = await paste(2)
  await editor.locator('.picture-zoom img').nth(1).waitFor()
  const first = await text()
  assert(!first.includes('剪贴板文字'))
  const files = [...first.matchAll(/!\[\]\(images\/(image-\d{8}-\d{6}-[\da-f]{8}\.png)\)/g)].map((m) => m[1])
  assert.equal(new Set(files).size, 2)
  assert.deepEqual((await readdir(images)).sort(), [...files].sort())
  for (const name of files) assert.deepEqual([...(await readFile(join(images, name)))], pixels)
  await press('ControlOrMeta+z')
  assert.equal(await text(), '# 相册\n\n')
  assert.equal((await readdir(images)).length, 2)
  await title('images').click()
  await title('本地相册/images/' + files[0]).click()
  await page.locator('.image-viewer img').waitFor()
  await press('Escape')
  await title('日记').click()
  await title('日记/一月').click()
  await title('本地相册/日记/一月/游记.md').click()
  await end()
  await paste()
  await page.keyboard.insertText('继续写作')
  const note = await text()
  const name = note.match(/\(\.\.\/\.\.\/images\/([^)]*)\)/)?.[1]
  assert(name)
  assert(note.endsWith('继续写作'))
  assert.deepEqual([...(await readFile(join(images, name)))], pixels)
  assert.deepEqual(await readdir(sub), ['游记.md'])
  assert.equal(await readFile(nested, 'utf8'), '# 游记\n\n')
  // Simulate saving the edited text, which remains outside of the image host.
  await writeFile(nested, note)
  await open()
  await title('日记').click()
  await title('日记/一月').click()
  await title('本地相册/日记/一月/游记.md').click()
  await page.waitForFunction(() => document.querySelector('.picture-zoom img')?.naturalWidth === 140)
  await end()
  await press('Enter')
  await page.keyboard.insertText('/图片')
  await page.getByRole('option', { name: '图片', exact: true }).click()
  await paste(1, true)
  const automatic = await page.getByLabel('图片路径', { exact: true }).inputValue()
  assert.match(automatic, /^\.\.\/\.\.\/images\/image-/)
  await page.getByRole('button', { name: '插入', exact: true }).click()
  assert((await text()).includes('(' + automatic + ')'))
  await title('Markdown 源码').click()
  await end()
  await paste()
  assert.equal((await text()).match(/\.\.\/\.\.\/images\//g).length, 3)
  assert.equal(writes.length, 5)
  const { id } = await local.openProject()
  await assert.rejects(local.writeImage(id, name, new Uint8Array([1])), { code: 'EEXIST' })
  await assert.rejects(local.writeImage(id, '../file.png', new Uint8Array([1])))
  assert.deepEqual([...(await readFile(join(images, name)))], pixels)
  const other = join(temp, 'other')
  await mkdir(other)
  await symlink(project, join(other, 'images'))
  const guarded = createProjectFiles(() => other, storage)
  const folder = await guarded.openProject()
  await assert.rejects(guarded.writeImage(folder.id, 'outside.png', new Uint8Array([1])))
  const button = (name) => page.getByRole('button', { name, exact: true })
  const field = (name) => page.locator('#storage-' + name)
  const waitFor = async (condition) => {
    for (let n = 0; n < 100; n++) {
      if (condition()) return
      await new Promise((resolve) => setTimeout(resolve, 20))
    }
    throw Error('Image operation did not finish')
  }
  await button('设置').click()
  await button('图片存储').click()
  assert.equal(await button('测试连接').count(), 0)
  assert.equal(await field('folder').inputValue(), 'images')
  await field('folder').fill('../bad')
  await button('保存设置').click()
  await page.locator('.storage-error').waitFor()
  await field('folder').fill('assets/照片')
  await button('对象存储').click()
  for (const name of ['MinIO', 'Cloudflare R2', '阿里云 OSS', '腾讯云 COS', '七牛云 Kodo', 'S3 兼容']) {
    await page.locator('.storage-select .type-trigger').click()
    assert.equal(await page.locator('.storage-select [role=menuitemradio]').count(), 6)
    await page.getByRole('menuitemradio', { name, exact: true }).click()
    assert.equal(await field('region').count(), ['Cloudflare R2', '七牛云 Kodo'].includes(name) ? 0 : 1)
  }
  for (const [key, value] of Object.entries({
    region: 'us-east-1',
    endpoint: 'https://s3.example.com',
    bucket: 'notes',
    base: 'https://cdn.example.com',
    access: 'test-key',
    secret: 'test-only-credential',
    prefix: 'docs',
  })) {
    await field(key).fill(value)
  }
  const beforeTests = writes.length
  const testConnection = () => button('测试连接').click()
  await field('bucket').fill('denied')
  await testConnection()
  await page.getByText(/存储桶拒绝访问/).waitFor()
  await field('bucket').fill('delayed')
  await testConnection()
  await waitFor(() => finishCheck)
  assert(await button('测试中…').isDisabled())
  assert(await button('保存设置').isDisabled())
  await field('bucket').fill('notes')
  finishCheck()
  await testConnection()
  await page.getByText(/连接成功，未检查上传权限/).waitFor()
  assert.equal(checks.at(-1).bucket, 'notes')
  assert.equal(vault.size, 0)
  assert.equal(writes.length, beforeTests)
  assert.equal(await field('secret').inputValue(), 'test-only-credential')
  await button('保存设置').click()
  await page.getByText('已应用到当前项目', { exact: true }).waitFor()
  assert.equal(await field('secret').inputValue(), '')
  await testConnection()
  await page.getByText(/连接成功，未检查上传权限/).waitFor()
  assert.equal(checks.length, 4)
  assert.equal(writes.length, beforeTests)
  assert(!(await page.evaluate(() => JSON.stringify(localStorage).includes('test-only-credential'))))
  await button('返回文稿').click()
  await end()
  await paste()
  await page.keyboard.insertText('上传中继续写作')
  await waitFor(() => release)
  assert.match(await text(), /\.\.\/\.\.\/assets\/照片\//)
  release()
  release = null
  await editor
    .getByText(/cdn\.example\.com/)
    .first()
    .waitFor()
  const after = await text()
  assert.match(after, /https:\/\/cdn\.example\.com\/docs\/image-/)
  assert(after.endsWith('上传中继续写作'))
  await title('即时渲染').click()
  assert.equal(await editor.locator('.md-picture.missing').count(), 0)
  await end()
  await paste()
  await waitFor(() => release)
  await title('本地相册/README.md').click()
  release()
  release = null
  await waitFor(() => writes.length >= 7)
  assert.equal(await text(), '# 相册\n\n')
  await title('本地相册/日记/一月/游记.md').click()
  assert.equal((await text()).match(/cdn\.example\.com/g).length, 2)
  succeed = false
  await end()
  await paste()
  await page.getByText(/上传失败，图片已保存在/).waitFor()
  assert.match(await text(), /assets\/照片\/image-.*png\)\n$/)
  assert.equal((await readdir(join(project, 'assets', '照片'))).length, 3)
  succeed = true
  const beforeUndoTest = await text()
  await end()
  await paste()
  await waitFor(() => release)
  release()
  release = null
  await waitFor(() => writes.length >= 9)
  await title('Markdown 源码').click()
  await page.waitForFunction(
    () => document.querySelector('.cm-content').innerText.match(/cdn\.example\.com/g)?.length === 3,
  )
  await editor.focus()
  const afterUpload = await text()
  await press('ControlOrMeta+z')
  assert.equal(await text(), beforeUndoTest)
  // KeyZ lets Shift produce "Z". A literal "z" triggers another undo on Linux.
  await press('ControlOrMeta+Shift+KeyZ')
  const beforeSwitch = await text()
  assert.equal(beforeSwitch, afterUpload)
  assert.equal(beforeSwitch.match(/cdn\.example\.com/g).length, 3)
  // Switching a provider and reopening the same note cannot migrate old objects.
  const writeCount = writes.length
  await button('设置').click()
  await button('图片存储').click()
  await page.locator('.storage-select .type-trigger').click()
  await page.getByRole('menuitemradio', { name: '阿里云 OSS' }).click()
  for (const [key, value] of Object.entries({
    bucket: 'new-notes',
    region: 'oss-cn-hangzhou',
    base: 'https://new.example.com',
    access: 'other-key',
    secret: 'other-secret',
  })) {
    await field(key).fill(value)
  }
  await testConnection()
  await page.getByText(/连接成功，未检查上传权限/).waitFor()
  await button('保存设置').click()
  await page.getByText('已应用到当前项目', { exact: true }).waitFor()
  await button('返回文稿').click()
  assert.equal(await text(), beforeSwitch)
  await writeFile(nested, beforeSwitch)
  await open()
  await title('日记').click()
  await title('日记/一月').click()
  await title('本地相册/日记/一月/游记.md').click()
  assert.equal(await text(), beforeSwitch)
  assert.equal(writes.length, writeCount)
  assert.equal(release, null)
  assert.equal(await editor.locator('.md-picture.missing').count(), 0)
  console.log('Draft checks, saved credentials, provider switch and reopen without upload passed')
  console.log('Six providers, project storage, deferred links, navigation and failure fallback passed')
  assert.deepEqual(errors, [])
  console.log(
    'Desktop image writes, paste, tree preview, undo, nested references, reload and collision checks passed',
  )
} finally {
  await browser.close()
  await rm(temp, { recursive: true, force: true })
}
