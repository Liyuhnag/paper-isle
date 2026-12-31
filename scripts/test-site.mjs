import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { resolve } from 'node:path'
import { chromium } from 'playwright'

// Test the built tree under the same subpath as the GitHub Pages project.
const base = 'https://liyuhnag.github.io/paper-isle/'
const directory = process.argv[2] || 'dist/site'
const live = directory === '--live'
const browser = await chromium.launch()
const context = await browser.newContext({ reducedMotion: 'reduce', acceptDownloads: true })
const errors = []
context.on('page', (page) => page.on('pageerror', (error) => errors.push(error.message)))
context.on('response', (res) => {
  if (res.status() >= 400) errors.push(res.url() + ' ' + res.status())
})
if (!live) {
  await context.route('**/*', async (route) => {
    const url = route.request().url()
    if (!url.startsWith(base)) {
      errors.push('Unexpected request ' + url)
      return route.abort()
    }
    const relative = decodeURIComponent(new URL(url).pathname.slice('/paper-isle/'.length))
    const file = resolve(directory, relative + (relative.endsWith('/') || !relative ? 'index.html' : ''))
    if (!file.startsWith(resolve(directory) + '/')) return route.abort()
    await route.fulfill({ path: file })
  })
}
const page = await context.newPage()
context.setDefaultTimeout(live ? 30000 : 7000)
const click = (selector) => page.locator(selector).click()
const imageReady = (selector) =>
  page.waitForFunction((s) => document.querySelector(s)?.naturalWidth > 0, selector)
const key = (k) => page.keyboard.press(k)
try {
  await page.goto(base)
  assert.equal(await page.locator('h1').innerText(), '读有所思，写有所成。')
  for (const width of [
    320, 375, 390, 419, 420, 640, 641, 734, 768, 833, 834, 900, 1024, 1068, 1069, 1280, 1440, 1920,
  ]) {
    await page.setViewportSize({ width, height: 844 })
    const sizes = await page.evaluate(() => [
      document.documentElement.scrollWidth,
      document.querySelector('.topbar').offsetHeight,
    ])
    assert.deepEqual(sizes, [width, 52], String(width))
    assert.equal(await page.locator('#open-menu').isVisible(), width <= 833)
  }
  assert.deepEqual(
    await page
      .locator('a[href^="#"]')
      .evaluateAll((tags) =>
        tags.filter((t) => !document.getElementById(t.hash.slice(1))).map((t) => t.href),
      ),
    [],
  )
  const downloads = await page.locator('a[href$=".zip"]').evaluateAll((tags) => tags.map((a) => a.href))
  assert.equal(downloads.length, 5)
  assert.equal(new Set(downloads).size, 1)
  assert.ok(downloads[0].endsWith('/v0.2.0/Paper-Isle-v0.2.0-macOS-arm64.zip'))
  // Verify light / dark theme toggle and persistence
  assert.equal(await page.evaluate(() => document.documentElement.dataset.theme), 'light')
  await click('#theme-toggle')
  assert.equal(await page.evaluate(() => document.documentElement.dataset.theme), 'dark')
  await page.reload()
  assert.equal(await page.evaluate(() => document.documentElement.dataset.theme), 'dark')
  await click('#theme-toggle')
  assert.equal(await page.evaluate(() => document.documentElement.dataset.theme), 'light')
  for (const width of [1440, 390]) {
    await page.setViewportSize({ width, height: 850 })
    await click('.brand')
    await click('.mac')
    const zoomImage = page.locator('#viewer img')
    await zoomImage.evaluate((img) => img.decode())
    await zoomImage.click()
    assert.ok(await page.locator('.zoomed').count())
    await key('Escape')
    if (width < 834) await click('#open-menu')
    await click('#menu-links a[href="#features"]')
    await click('#tab-write')
    assert.ok(await page.locator('#panel-write img').isVisible())
    await page.locator('#tab-write').focus()
    await key('ArrowRight')
    assert.equal(await page.locator('#tab-read').getAttribute('aria-selected'), 'true')
    await imageReady('#panel-read img')
    await click('#panel-read button')
    await zoomImage.evaluate((img) => img.decode())
    await click('#viewer .close')
    await click('#tab-agent')
    await imageReady('#panel-agent img')
    // Tile A: test built-in theme switch, slash commands, and real screenshot zoom
    await click('[data-paper="book"]')
    assert.equal(await page.locator('#slash-playground').getAttribute('data-paper-theme'), 'book')
    await click('[data-cmd="table"]')
    assert.ok(await page.locator('#slash-slot table').isVisible())
    await click('#play-tab-shot')
    await click('.tile-shot')
    await zoomImage.evaluate((img) => img.decode())
    await click('#viewer .close')
    await click('#play-tab-live')
    // Tile B: diff accept, reject, streaming variant, and context JSON tab
    await click('#diff-stream')
    await click('#diff-accept')
    assert.equal(await page.locator('#diff-demo').getAttribute('data-state'), 'accepted')
    assert.equal(await page.locator('#diff-proposal').isVisible(), false)
    assert.equal(await page.locator('#diff-result').isVisible(), true)
    await click('#diff-reset')
    assert.equal(await page.locator('#diff-demo').getAttribute('data-state'), 'pending')
    assert.equal(await page.locator('#diff-proposal').isVisible(), true)
    await click('#diff-reject')
    assert.equal(await page.locator('#diff-demo').getAttribute('data-state'), 'rejected')
    assert.equal(await page.locator('#diff-proposal').isVisible(), false)
    await click('#diff-reset')
    await click('#wb-tab-ctx')
    assert.equal(await page.locator('#wb-panel-ctx').isVisible(), true)
    assert.equal(await page.locator('#wb-panel-diff').isVisible(), false)
    await click('#wb-tab-diff')
    assert.equal(await page.locator('#wb-panel-diff').isVisible(), true)
    // Tile C: interactive draft -> shelf version simulator
    const beforeDraft = await page.locator('#draft-ver').innerText()
    const nextNum = Number(beforeDraft.match(/\d+/)[0]) + 1
    await click('#sim-save')
    assert.match(await page.locator('#draft-ver').innerText(), new RegExp(`第 ${nextNum} 稿`))
    await click('#sim-publish')
    await page.waitForFunction(
      (n) => document.querySelector('#shelf-ver')?.textContent.includes(`第 ${n} 稿`),
      nextNum,
    )
    await click('[data-open="roadmap"]')
    assert.ok(await page.locator('#roadmap').isVisible())
    await key('Escape')
    await click('.phones')
    await zoomImage.evaluate((img) => img.decode())
    await click('#viewer .close')
    await page.locator('.vista-bg').scrollIntoViewIfNeeded()
    await imageReady('.vista-bg')
    await click('[data-open="finder"]')
    await page.fill('#query', '阅读笔记')
    await key('Enter')
    await page.waitForURL('**/#features')
    assert.ok(await page.locator('#panel-read img').isVisible())
    await click('[data-open="finder"]')
    await page.fill('#query', '安装包')
    await click('#results a')
    await page.locator('#install[open]').waitFor()
    await click('#install summary')
    assert.equal(await page.locator('#install').getAttribute('open'), null)
    await click('#files summary')
    assert.ok(await page.locator('#files p').isVisible())
    await click('#files summary')
  }
  await page.setViewportSize({ width: 1280, height: 840 })
  await click('.brand')
  const popup = context.waitForEvent('page')
  await click('.hero .outline')
  const editor = await popup
  const heading = editor.locator('.journal .level1')
  await heading.waitFor()
  assert.match(await heading.innerText(), /山野漫游计划/)
  await heading.click()
  await editor.keyboard.press('End')
  await editor.keyboard.insertText(' · 网页体验')
  const download = editor.waitForEvent('download')
  await editor.keyboard.press('ControlOrMeta+s')
  const saved = await download
  assert.match(await readFile(await saved.path(), 'utf8'), /山野漫游计划 · 网页体验/)
  await editor.close()
  assert.deepEqual(errors, [])
  console.log(
    'PASS',
    live ? base : directory,
    '18 widths, navigation, gallery, zoom, plan, search, FAQ, demo editing and Markdown export',
  )
} finally {
  if (errors.length) console.error(errors)
  await browser.close()
}
