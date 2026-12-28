import assert from 'node:assert/strict'
import { chromium } from 'playwright'
import { readFile } from 'node:fs/promises'

const browser = await chromium.launch()
const page = await browser.newPage({ viewport: { width: 1320, height: 896 } })
page.setDefaultTimeout(2800)
const errors = []
page.on('pageerror', (e) => errors.push(e))
const title = (name) => page.getByTitle(name, { exact: true }).and(page.locator('button'))
const editor = page.locator('.cm-content')
const table = page.locator('.md-table')
const headings = page.locator('.journal .heading')
const activeCell = table.locator('th:focus,td:focus')
const press = (key) => page.keyboard.press(key)
const insert = (text) => page.keyboard.insertText(text)
const size = () => headings.evaluateAll((nodes) => nodes.map((e) => parseFloat(getComputedStyle(e).fontSize)))
const colors = () => headings.evaluateAll((nodes) => nodes.map((e) => getComputedStyle(e).color))
const ink = headings.locator('.heading-ink')
const strong = editor.locator('.StrongEmphasis')
const italic = editor.locator('.Emphasis')
const strike = editor.locator('.Strikethrough')
const css = (locator, key) => locator.evaluate((el, key) => getComputedStyle(el)[key], key)
async function checkEmphasis(tilted, deleted) {
  assert.equal(await css(tilted, 'fontStyle'), 'italic')
  assert.equal(await css(deleted, 'textDecorationLine'), 'line-through')
  assert.equal(await css(deleted, 'textDecorationStyle'), 'solid')
}
async function checkBold(node) {
  const style = await node.evaluate((el) => {
    const { fontWeight, textDecorationLine, backgroundImage } = getComputedStyle(el)
    return { fontWeight, textDecorationLine, backgroundImage }
  })
  assert.deepEqual(style, { fontWeight: '700', textDecorationLine: 'none', backgroundImage: 'none' })
}
async function replaceNote(text) {
  await editor.focus()
  await press('ControlOrMeta+a')
  await insert(text)
  await title('更多操作').click()
  await press('Escape')
}
async function contents() {
  const download = page.waitForEvent('download')
  await press('ControlOrMeta+s')
  return readFile(await (await download).path(), 'utf8')
}
try {
  await page.goto(new URL('../index.html', import.meta.url).href)
  await title('项目 · 个人笔记').click()
  await title('个人笔记/Markdown 排版示例.md').click()
  await table.waitFor()
  const sample = await readFile(new URL('../assets/Markdown 排版示例.md', import.meta.url), 'utf8')
  assert.equal(await contents(), sample)
  assert.deepEqual((await size()).map(Math.round), [40, 29, 24, 20, 18])
  const light = await colors()
  assert.equal(new Set(light).size, 1)
  assert.deepEqual(await ink.allTextContents(), ['山野徒步手记', '环湖路线'])
  assert(
    await headings.evaluateAll((nodes) =>
      nodes.every((e) => getComputedStyle(e, '::after').content === '""'),
    ),
  )
  const dots = await headings.evaluateAll((nodes) =>
    nodes.slice(2).map((e) => getComputedStyle(e, '::after').maskImage),
  )
  assert(dots.every((mask) => mask.includes('image/svg+xml')))
  assert.equal(new Set(dots).size, 3)
  assert.equal(await headings.first().evaluate((e) => getComputedStyle(e).textAlign), 'center')
  for (let i = 1; i <= 5; i++) {
    const row = headings.nth(i - 1)
    assert.equal(await row.getAttribute('aria-level'), String(i))
    assert(!(await row.innerText()).includes('#'))
    await row.click()
    assert((await row.innerText()).startsWith('#'.repeat(i) + ' '))
    if (i <= 2) assert(!(await ink.nth(i - 1).textContent()).includes('#'))
  }
  assert.equal(await table.locator('tbody tr').count(), 5)
  for (const selector of ['th', 'tbody tr:first-child td']) {
    assert.deepEqual(
      await table.locator(selector).evaluateAll((cells) => cells.map((c) => getComputedStyle(c).textAlign)),
      ['left', 'center', 'right', 'right'],
    )
  }
  assert.equal(await table.locator('strong').last().innerText(), '8.6 km')
  await checkBold(strong.first())
  await checkBold(table.locator('strong').last())
  await checkEmphasis(italic.first(), strike.first())
  await checkEmphasis(table.locator('em'), table.locator('del'))
  const lightItalic = await css(italic.first(), 'color')
  const lightStrike = await css(strike.first(), 'color')
  assert.notEqual(lightItalic, lightStrike)
  await italic.nth(1).click()
  assert.equal(await italic.nth(1).textContent(), '松林里的小径')
  assert.equal(await strike.first().textContent(), '湖边的近路')
  const markers = italic.nth(1).locator('..').locator('.syntax')
  assert.deepEqual(await markers.allTextContents(), ['~~', '~~', '*', '*', '**', '**'])
  assert.equal(await css(markers.first(), 'textDecorationLine'), 'none')
  assert.equal(await css(markers.nth(2), 'fontStyle'), 'normal')
  await strong.first().click()
  assert.equal(await strong.first().innerText(), '六月的第一场雨')
  assert.equal(await strong.first().locator('..').locator('.syntax').first().innerText(), '**')
  await checkBold(strong.first())
  await title('Markdown 源码').click()
  assert.equal(await css(italic.first(), 'fontStyle'), 'normal')
  assert.equal(await css(strike.first(), 'textDecorationLine'), 'none')
  assert.equal(await contents(), sample)
  assert.equal(await table.count(), 0)
  assert.equal(await headings.count(), 0)
  assert.match(await editor.innerText(), /##### 分段记录/)
  await title('即时渲染').click()
  await title('深色模式').click()
  await checkEmphasis(italic.first(), strike.first())
  assert.notEqual(await css(italic.first(), 'color'), lightItalic)
  assert.notEqual(await css(strike.first(), 'color'), lightStrike)
  await checkBold(strong.first())
  await checkBold(table.locator('strong').last())
  const dark = await colors()
  assert.equal(new Set(dark).size, 1)
  assert(dark.every((color, i) => color !== light[i]))
  await table.locator('tbody tr').nth(1).locator('td').last().click()
  assert.equal(await activeCell.textContent(), '2.4 km')
  await press('ControlOrMeta+a')
  await insert('3.1 km')
  assert.equal(await activeCell.textContent(), '3.1 km')
  assert.equal(await contents(), sample.replace('2.4 km', '3.1 km'))
  await press('ControlOrMeta+z')
  assert.equal(await activeCell.textContent(), '2.4 km')
  await press('ControlOrMeta+Shift+KeyZ')
  assert.equal(await activeCell.textContent(), '3.1 km')
  await headings.first().click()
  await table.waitFor()
  assert.equal(await contents(), sample.replace('2.4 km', '3.1 km'))
  await press('ControlOrMeta+z')
  assert.equal(await contents(), sample)

  const escaped =
    '# 预览\n\n左 | 中 | 右\n:--- | :---: | ---:\n**山\\|水** | [路线](a) | `x\\|y`\n空 | | **42**\n\n完'
  await replaceNote(escaped)
  await table.waitFor()
  assert.deepEqual(await table.locator('td').allTextContents(), ['山|水', '路线', 'x|y', '空', '', '42'])
  assert.equal(await table.locator('a').count(), 0)
  await headings.first().click()
  await press('End')
  await insert(' 加长标题')
  await table.locator('td').last().click()
  await press('ControlOrMeta+a')
  await insert('45')
  const updated = escaped.replace('预览', '预览 加长标题').replace('**42**', '**45**')
  assert.equal(await contents(), updated)
  await press('Shift+Tab')
  assert.equal(await activeCell.textContent(), '')
  const ime = await page.context().newCDPSession(page)
  for (const text of ['s', 'shan', '山']) {
    await ime.send('Input.imeSetComposition', {
      text,
      selectionStart: text.length,
      selectionEnd: text.length,
    })
    assert.equal(await activeCell.textContent(), text)
  }
  await ime.send('Input.insertText', { text: '山' })
  await insert('|水')
  await press('Shift+Enter')
  assert.equal(await activeCell.textContent(), '路线')
  await insert('路')
  await press('ControlOrMeta+z')
  assert.equal(await activeCell.textContent(), '路线')
  await insert('走')
  await press('Enter')
  assert.equal(await activeCell.textContent(), '山|水')
  await press('Tab')
  assert.equal(await activeCell.locator('strong').textContent(), '45')
  await press('Escape')
  assert.equal(await activeCell.count(), 0)
  assert.equal(await contents(), updated.replace('[路线]', '[走]').replace('空 | |', '空 | 山\\|水 |'))

  await replaceNote('甲 | 乙 | 丙\n--- | --- | ---\n短行\n\n正文')
  await table.locator('th').first().click()
  await press('ControlOrMeta+a')
  await press('Backspace')
  assert.equal(await activeCell.textContent(), '')
  await page.keyboard.type('abc')
  await table.locator('td').last().click()
  await insert('补齐')
  await title('Markdown 源码').click()
  assert.match(await editor.innerText(), /abc \| 乙 \| 丙\n--- \| --- \| ---\n短行 \| \| 补齐/)
  await title('即时渲染').click()
  assert.deepEqual(await table.locator('td').allTextContents(), ['短行', '', '补齐'])

  await title('收起 Agent').click()
  await title('收起侧栏').click()
  await page.setViewportSize({ width: 360, height: 700 })
  await replaceNote('# 宽表\n\nA|B|C|D|E|F|G|H\n---|---|---|---|---|---|---|---\n1|2|3|4|5|6|7|8\n\n正文')
  await table.waitFor()
  assert(await page.locator('.md-table-scroll').evaluate((el) => el.scrollWidth > el.clientWidth))
  assert(await page.locator('.cm-scroller').evaluate((el) => el.scrollWidth <= el.clientWidth + 1))
  await table.locator('td').last().click()
  await press('ControlOrMeta+a')
  await insert('末列')
  assert.match(await contents(), /7\|末列\n/)
  await replaceNote('文档标题\n===\n\n下面一节\n---\n\n正文')
  assert.deepEqual(await headings.allTextContents(), ['文档标题', '下面一节'])
  assert.deepEqual(await ink.allTextContents(), ['文档标题', '下面一节'])
  await replaceNote(
    '# 样式 test\n\n# 一级标题\n## 二级标题\n### 三级标题\n#### 四级标题\n##### 五级标题\n\n正文',
  )
  assert.deepEqual((await size()).map(Math.round), [40, 34, 29, 24, 20, 18])
  assert.equal(await headings.nth(1).evaluate((e) => getComputedStyle(e).textAlign), 'left')
  assert.equal(new Set(await colors()).size, 1)
  const longTitle = '山野徒步手记，沿着松林间的小径走到湖边'
  await replaceNote('# ' + longTitle + ' ##\n\n下一段')
  assert.equal(await ink.textContent(), longTitle)
  assert(await ink.evaluate((el) => el.getClientRects().length > 1))
  assert(await editor.evaluate((el) => el.scrollWidth <= el.clientWidth + 1))
  const boldSample = [
    '#### **小标题**',
    '这里是 __' + longTitle + '，听风穿过松林的声音__。',
    '> **引用**',
    '- [**出发**](a) 和 **[返程](b)**',
    '`**纯文本**`',
    '```\n**代码块**\n```',
  ].join('\n\n')
  await replaceNote(boldSample)
  assert.deepEqual(await strong.allTextContents(), [
    '小标题',
    longTitle + '，听风穿过松林的声音',
    '引用',
    '出发',
    '返程',
  ])
  assert(await strong.nth(1).evaluate((el) => el.getClientRects().length > 1))
  await checkBold(strong.nth(1))
  assert.deepEqual(
    await editor
      .locator('.link')
      .evaluateAll((nodes) => nodes.map((el) => getComputedStyle(el).textDecorationLine)),
    ['underline', 'underline'],
  )
  assert.equal(await contents(), boldSample)
  await replaceNote('选中加粗')
  await editor.focus()
  await press('ControlOrMeta+a')
  await press('ControlOrMeta+b')
  await checkBold(strong)
  assert.equal(await contents(), '**选中加粗**')
  await press('ControlOrMeta+b')
  assert.equal(await strong.count(), 0)
  assert.equal(await contents(), '选中加粗')
  await replaceNote('选中斜体')
  await editor.focus()
  await press('ControlOrMeta+a')
  await press('ControlOrMeta+i')
  assert.equal(await css(italic, 'fontStyle'), 'italic')
  assert.equal(await contents(), '*选中斜体*')
  await press('ControlOrMeta+i')
  assert.equal(await contents(), '选中斜体')
  const mixed = [
    '_' + longTitle + '，松林里的小径_',
    '~~' + longTitle + '，湖边的近路~~',
    '~~***旧行程***~~',
    '`*代码* ~~代码~~`',
    '```\n_代码_ ~~代码~~\n```',
  ].join('\n\n')
  await replaceNote(mixed)
  for (const spans of [italic, strike]) {
    assert.equal(await spans.count(), 2)
    assert(await spans.first().evaluate((el) => el.getClientRects().length > 1))
  }
  await checkEmphasis(italic.last(), strike.last())
  assert.equal(await css(italic.last(), 'color'), await css(strike.last(), 'color'))
  assert.equal(await css(strong, 'color'), await css(strike.last(), 'color'))
  assert.equal(await css(strong, 'fontWeight'), '700')
  assert.equal(await contents(), mixed)
  assert.deepEqual(errors, [])
  console.log('H1–H5, bold, italic, strikethrough, Markdown markers, table alignment and cell editing passed')
} catch (e) {
  console.log(errors)
  await page.screenshot({ path: '/tmp/isle-types-error.png' })
  throw e
} finally {
  await browser.close()
}
