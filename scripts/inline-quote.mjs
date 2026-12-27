import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { chromium } from 'playwright'

const browser = await chromium.launch()
const page = await browser.newPage({ viewport: { width: 1320, height: 880 } })
page.setDefaultTimeout(3200)
const errors = []
page.on('pageerror', (e) => errors.push(e))
const editor = page.locator('.cm-content')
const codes = editor.locator('code.InlineCode')
const quotes = editor.locator('.quote')
const menu = page.locator('.command-menu')
const title = (name) => page.getByTitle(name, { exact: true }).and(page.locator('button'))
const press = (key) => page.keyboard.press(key)
const type = (text) => page.keyboard.insertText(text)
const style = (node, key) => node.evaluate((el, key) => getComputedStyle(el)[key], key)
async function replace(text) {
  await editor.focus()
  await press('ControlOrMeta+a')
  await type(text)
}
async function contents() {
  const download = page.waitForEvent('download')
  await press('ControlOrMeta+s')
  return readFile(await (await download).path(), 'utf8')
}
try {
  await page.goto(new URL('../index.html', import.meta.url).href)
  await title('项目 · 个人笔记').click()
  await title('个人笔记/行内代码与引用.md').click()
  const sample = await readFile(new URL('../assets/行内代码与引用.md', import.meta.url), 'utf8')
  assert.equal(await contents(), sample)
  assert.deepEqual(await codes.allTextContents(), [
    'pine.wav',
    'ffprobe pine.wav',
    '00:01:20',
    '5s',
    'sounds/morning.flac',
  ])
  assert.equal(await quotes.count(), 5)
  assert.equal(await editor.locator('.quote-start').count(), 2)
  assert.equal(await editor.locator('.quote-end').count(), 2)
  assert.equal(await quotes.last().getAttribute('data-quote-depth'), '2')
  // One continuous outline and a single decorative sparkle per quote, even when nested.
  for (const [i, row] of (await quotes.all()).entries()) {
    const start = i === 0 || i === 1
    const end = i === 0 || i === 4
    assert.equal(await style(row, 'borderLeftWidth'), '1px')
    assert.equal(await style(row, 'borderRightWidth'), '1px')
    assert.equal(await style(row, 'borderTopWidth'), start ? '1px' : '0px')
    assert.equal(await style(row, 'borderBottomWidth'), end ? '1px' : '0px')
    assert.equal(parseFloat(await style(row, 'borderTopLeftRadius')) > 0, start)
    assert.equal(parseFloat(await style(row, 'borderBottomRightRadius')) > 0, end)
    assert.equal(await row.evaluate((el) => getComputedStyle(el, '::after').content.includes('✨')), start)
  }
  assert(!/[`>]/.test(await editor.innerText()))
  assert.match(await style(codes.first(), 'fontFamily'), /monospace/)
  const codeColor = await style(codes.first(), 'color')
  const quoteColor = await style(quotes.first(), 'backgroundColor')
  await codes.nth(1).click()
  assert.deepEqual(await codes.nth(1).locator('..').locator('.syntax').allTextContents(), ['`', '`'])
  await quotes.first().click()
  assert.equal(await quotes.first().locator('.syntax').textContent(), '>')
  await title('Markdown 源码').click()
  assert.equal(await quotes.count(), 0)
  assert.equal(await style(codes.first(), 'backgroundColor'), 'rgba(0, 0, 0, 0)')
  assert.match(await editor.innerText(), /> > 第二遍听/)
  await title('即时渲染').click()
  await title('深色模式').click()
  assert.notEqual(await style(codes.first(), 'color'), codeColor)
  assert.notEqual(await style(quotes.first(), 'backgroundColor'), quoteColor)
  assert(await quotes.first().evaluate((el) => getComputedStyle(el, '::after').content.includes('💡')))
  assert.equal(await contents(), sample)

  await replace('/hndm')
  await press('Enter')
  await press('/')
  await type('tmp/@notes')
  assert.equal(await menu.count(), 0)
  assert.equal(await contents(), '`/tmp/@notes`')
  await replace('单独的 `')
  await press('@')
  assert.equal(await menu.count(), 0)
  await type('todo`')
  await press('/')
  await menu.waitFor()
  await press('Escape')
  await replace('a`b')
  await press('ControlOrMeta+a')
  await press('/')
  await page.getByRole('option', { name: '行内代码', exact: true }).click()
  assert.equal(await codes.textContent(), 'a`b')
  assert.equal(await contents(), '``a`b``')
  await press('ControlOrMeta+z')
  assert.equal(await contents(), 'a`b')

  await replace('/yy')
  await press('Enter')
  await type('开头')
  await press('Enter')
  await type('下一行')
  await press('Enter')
  await press('Enter')
  await type('正文')
  assert.equal(await contents(), '> 开头\n> 下一行\n\n正文')
  assert.equal(await quotes.count(), 2)
  await replace('# 小标题\n- 清单\n- [ ] 任务')
  await press('ControlOrMeta+a')
  await press('/')
  await page.getByRole('option', { name: '引用', exact: true }).click()
  assert.equal(await contents(), '> # 小标题\n> - 清单\n> - [ ] 任务')
  await title('更多操作').click()
  await press('Escape')
  assert.equal(await editor.locator('.quote-heading').count(), 1)
  await editor.locator('.quote input[type=checkbox]').click()
  assert.equal(await contents(), '> # 小标题\n> - 清单\n> - [x] 任务')
  await replace('> 开头\n下一行\n> `**code**`\n\n| 名称 |\n| --- |\n| `` `js` `` |\n\n正文')
  assert.equal(await quotes.count(), 3)
  assert.equal(await editor.locator('.StrongEmphasis').count(), 0)
  assert.equal(await editor.locator('td code').textContent(), '`js`')
  await title('收起 Agent').click()
  await title('收起侧栏').click()
  await page.setViewportSize({ width: 320, height: 680 })
  await replace('> > `' + 'very/long/path/'.repeat(12) + '`\n\n正文')
  assert(await codes.evaluate((el) => el.getClientRects().length > 1))
  assert(await page.locator('.cm-scroller').evaluate((el) => el.scrollWidth <= el.clientWidth + 1))
  assert.deepEqual(errors, [])
  console.log('Inline code, commands, quotes, nesting, table cells, dark mode, export and wrapping passed')
} catch (error) {
  await page.screenshot({ path: '/tmp/isle-inline-quote-failure.png' })
  console.log(errors)
  throw error
} finally {
  await browser.close()
}
