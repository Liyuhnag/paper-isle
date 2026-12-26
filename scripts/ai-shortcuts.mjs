import { chromium } from 'playwright'
import assert from 'node:assert/strict'
const browser = await chromium.launch()
const page = await browser.newPage({ viewport: { width: 1280, height: 908 } })
page.setDefaultTimeout(4000)
const errors = []
page.on('pageerror', (e) => errors.push(e))
const button = (name) => page.getByRole('button', { name, exact: true })
const input = (name) => page.getByLabel(name, { exact: true })
const edit = page.locator('.cm-content')
const draft = page.locator('.composer textarea')
const press = (key) => page.keyboard.press(key)
const type = (text) => page.keyboard.insertText(text)
const aiSettings = async () => {
  await button('AI 快捷命令').click()
  await button('快捷命令设置').click()
  await input('润色文字简写').waitFor()
}
const close = () => button('返回文稿').click()
const prompt = (text) => input('AI 提示词').fill(text)
const save = () => button('保存命令').click()
const toggle = () => page.getByRole('switch', { name: 'AI 简写直接应用' }).click()
const verifyDraft = async (expected) => {
  await page.locator('.composer textarea:focus').waitFor()
  assert.equal(await draft.inputValue(), expected)
  assert.equal(await page.locator('.messages section').count(), 0)
}
const invoke = async (text, expected) => {
  await edit.focus()
  await press('ControlOrMeta+End')
  await press('Enter')
  await type(text)
  await verifyDraft(expected)
  assert(!(await edit.innerText()).includes(text))
}
try {
  await page.goto(new URL('../index.html', import.meta.url).href)
  await edit.waitFor()
  // Upgrade an existing local library, including a disabled item and a renamed Markdown alias.
  await page.evaluate(() =>
    localStorage.setItem(
      'paper-isle.shortcuts.v1',
      JSON.stringify({
        markdown: '/',
        ai: '@',
        pinyin: true,
        instant: false,
        hidden: ['markdown/删除线'],
        aliases: { 'markdown/二级标题': '2', 'markdown/引用': 'q' },
        custom: [{ kind: 'ai', title: '旧命令', content: '保留这份草稿' }],
      }),
    ),
  )
  await page.reload()
  await aiSettings()
  assert.equal(await input('润色文字简写').inputValue(), 'rs')
  assert.equal(await input('旧命令简写').inputValue(), '')
  await button('编辑提示词 润色文字').click()
  assert.match(await input('AI 提示词').inputValue(), /润色文字/)
  await input('润色文字简写').fill('@zj')
  await page.getByText('「总结笔记」已使用此简写').waitFor()
  assert(await button('保存命令').isDisabled())
  await input('润色文字简写').fill('＠2')
  const polish = '优化语序，删除多余形容词。\n保留数字与引用。'
  await prompt(polish)
  await save()
  assert.equal(await input('润色文字简写').inputValue(), '2')
  await button('编辑命令 总结笔记').click()
  await prompt('提取三条核心观点。')
  await save()
  await button('添加 AI 提示词').click()
  await input('命令名称').fill('翻译成英文')
  await input('AI 命令简写').fill('@FY')
  await prompt('翻译成英文，保留 Markdown 标记。')
  await save()
  await input('旧命令简写').fill('1')
  await input('旧命令简写').press('Enter')
  await close()
  await page.reload()
  await page.locator('.journal .level1').click()
  await press('Home')
  await press('Shift+End')
  await press('@')
  await input('搜索快捷命令').fill('@2')
  const choice = page.getByRole('option', { name: '润色文字' })
  assert.equal(await choice.locator('kbd').innerText(), '@2')
  await press('Enter')
  await verifyDraft(polish)
  await page.locator('.pin-sample').click()
  const inspection = page.locator('.target-preview')
  assert.match(await inspection.innerText(), /【选区开始】# 山野漫游计划【选区结束】/)
  assert((await inspection.innerText()).includes(polish))
  await page.getByTitle('关闭预览').click()
  await button('Markdown 快捷命令').click()
  await input('搜索快捷命令').fill('2')
  assert.equal(await page.getByRole('option').getAttribute('aria-label'), '二级标题')
  await input('搜索快捷命令').fill('q')
  assert.equal(await page.getByRole('option').first().getAttribute('aria-label'), '引用')
  await press('Escape')
  await aiSettings()
  await toggle()
  await close()
  await invoke('@1', '保留这份草稿')
  await invoke('@fy', '翻译成英文，保留 Markdown 标记。')
  await invoke('@zj', '提取三条核心观点。')
  await page.locator('.pin-sample').click()
  assert.match(await inspection.innerText(), /用于总结的全文/)
  await page.getByTitle('关闭预览').click()
  await aiSettings()
  await button('编辑命令 翻译成英文').click()
  await input('命令名称').fill('简明翻译')
  await prompt('译为英文，句子尽量简短。')
  await save()
  assert.equal(await input('简明翻译简写').inputValue(), 'fy')
  await input('AI 助手触发符').fill(';')
  await button('编辑命令 检查格式').click()
  await prompt('定位缩进不一致的行。')
  await save()
  await close()
  await page.getByTitle('旅行手记/行程计划/行程配置.yaml', { exact: true }).click()
  await invoke(';jc', '定位缩进不一致的行。')
  await invoke(';fy', '译为英文，句子尽量简短。')
  await aiSettings()
  await button('编辑命令 润色文字').click()
  await button('恢复默认提示词').click()
  await save()
  assert.equal(await input('润色文字简写').inputValue(), '2')
  await button('编辑命令 润色文字').click()
  assert.match(await input('AI 提示词').inputValue(), /润色文字/)
  await page.setViewportSize({ width: 335, height: 760 })
  await input('AI 提示词').scrollIntoViewIfNeeded()
  await page.screenshot({ path: '/tmp/isle-ai-mobile.png' })
  assert(await page.locator('.settings-scroll').evaluate((el) => el.scrollWidth === el.clientWidth))
  await button('取消').click()
  await button('恢复默认').click()
  assert.equal(await input('润色文字简写').inputValue(), 'rs')
  assert.equal(await input('简明翻译简写').inputValue(), '')
  await button('编辑命令 总结笔记').click()
  assert.match(await input('AI 提示词').inputValue(), /总结笔记的主要内容/)
  assert.deepEqual(errors, [])
  console.log(
    'AI aliases, prompt overrides, custom commands, local migration, targeting, source files and reset passed',
  )
} catch (e) {
  console.log(errors)
  await page.screenshot({ path: '/tmp/isle-ai-failure.png' })
  throw e
} finally {
  await browser.close()
}
