// Exercise the independently built site across breakpoints, design tokens, interactions and the bundled demo.
import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { resolve } from 'node:path'
import { chromium } from 'playwright'

const target = process.argv[2]
const live = target === '--live'
const directory = live ? '' : target || 'dist/site'
const base = 'https://liyuhnag.github.io/paper-isle/'
const errors = []
const browser = await chromium.launch()
const context = await browser.newContext({ acceptDownloads: true })
context.on('page', (tab) => {
  tab.on('pageerror', (error) => errors.push(error.message))
  tab.on('console', (entry) => {
    if (entry.type() === 'error') errors.push(entry.text())
  })
})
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

  // Verify Apple-design-analysis token invariants at 1440px
  await page.setViewportSize({ width: 1440, height: 900 })
  const tokens = await page.evaluate(() => {
    const cs = (sel) => getComputedStyle(document.querySelector(sel))
    return {
      heroSize: cs('h1').fontSize,
      heroWeight: cs('h1').fontWeight,
      bodySize: cs('body').fontSize,
      bodyWeight: cs('body').fontWeight,
      primaryBg: cs('.pill.store-hero').backgroundColor,
      circleSize: [cs('#gal-next').width, cs('#gal-next').height],
      cardRadius: cs('.spec-card').borderRadius,
      vistaRadius: cs('.env-quote-card').borderRadius,
      hasWeight500: Array.from(document.querySelectorAll('*')).some(
        (el) => getComputedStyle(el).fontWeight === '500',
      ),
    }
  })
  assert.equal(tokens.heroSize, '56px')
  assert.equal(tokens.heroWeight, '600')
  assert.equal(tokens.bodySize, '17px')
  assert.equal(tokens.bodyWeight, '400')
  assert.equal(tokens.primaryBg, 'rgb(0, 102, 204)')
  assert.deepEqual(tokens.circleSize, ['44px', '44px'])
  assert.equal(tokens.cardRadius, '18px')
  assert.equal(tokens.vistaRadius, '0px')
  assert.equal(tokens.hasWeight500, false)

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

  // Light / Dark dual theme + reload persistence + dark tile surface tokens
  assert.equal(await page.evaluate(() => document.documentElement.dataset.theme), 'light')
  await click('#theme-toggle')
  await page.waitForFunction(() => document.documentElement.dataset.theme === 'dark')
  const darkSurfaces = await page.evaluate(() => [
    getComputedStyle(document.querySelector('#overview')).backgroundColor,
    getComputedStyle(document.querySelector('#highlights')).backgroundColor,
    getComputedStyle(document.querySelector('#studio')).backgroundColor,
    getComputedStyle(document.querySelector('footer')).backgroundColor,
  ])
  assert.deepEqual(darkSurfaces, [
    'rgb(0, 0, 0)',
    'rgb(39, 39, 41)',
    'rgb(42, 42, 44)',
    'rgb(37, 37, 39)',
  ])
  await page.reload()
  assert.equal(await page.evaluate(() => document.documentElement.dataset.theme), 'dark')
  await click('#theme-toggle')
  await page.waitForFunction(() => document.documentElement.dataset.theme === 'light')

  for (const width of [1440, 390]) {
    await page.setViewportSize({ width, height: 850 })
    await click('.brand')
    await click('.mac')
    const zoomImage = page.locator('#viewer img')
    await zoomImage.evaluate((img) => img.decode())
    await zoomImage.click()
    assert.ok(await page.locator('.zoomed').count())
    await key('Escape')

    // Carousel navigation & zoom
    if (width < 834) await click('#open-menu')
    await click('#menu-links a[href="#highlights"]')
    await click('#gallery-dots .dot:nth-child(2)')
    await imageReady('#slide-agent img')
    await click('#slide-menu .gal-shot')
    await zoomImage.evaluate((img) => img.decode())
    await click('#viewer .close')

    // Interactive DIY Custom Style Studio: preset, custom accent, H1/H2/font/lh, live Theme JSON, inline polish, slash cmd, context JSON
    await click('.finish-chip[data-paper="book"]')
    assert.equal(await page.locator('#paper-stage').getAttribute('data-paper-theme'), 'book')
    await click('.accent-chip[data-color="#2a7b6f"]')
    await click('.diy-h1[data-h1="left"]')
    await click('.diy-h2[data-h2="capsule"]')
    await click('.diy-font[data-font="serif"]')
    await click('.diy-lh[data-lh="2"]')
    assert.equal(await page.locator('#paper-stage').getAttribute('data-h1-align'), 'left')
    assert.equal(await page.locator('#paper-stage').getAttribute('data-h2-style'), 'capsule')
    assert.equal(await page.locator('#paper-stage').getAttribute('data-paper-font'), 'serif')
    await click('#btn-theme-json')
    assert.equal(await page.locator('#studio-theme-json').isVisible(), true)
    const exportedJson = await page.locator('#theme-json-code').innerText()
    assert.match(exportedJson, /"align": "left"/)
    assert.match(exportedJson, /"h2Style": "capsule"/)
    assert.match(exportedJson, /"accent": "#2a7b6f"/)
    await click('#btn-theme-json')
    assert.equal(await page.locator('#studio-doc').isVisible(), true)
    await click('#btn-polish')
    assert.equal(await page.locator('#inline-review').isVisible(), true)
    await click('#review-accept')
    assert.equal(await page.locator('#inline-review').isVisible(), false)
    await click('.slash-pill[data-cmd="table"]')
    assert.ok(await page.locator('#paper-slot table').isVisible())
    await click('#btn-ctx')
    assert.equal(await page.locator('#studio-ctx').isVisible(), true)
    await click('#btn-ctx')
    assert.equal(await page.locator('#studio-doc').isVisible(), true)
    await click('#btn-diy-reset')
    assert.equal(await page.locator('#paper-stage').getAttribute('data-h1-align'), 'center')

    // Open-Source terminal switcher
    await click('#term-verify')
    assert.match(await page.locator('#term-code').innerText(), /shasum -a 256/)
    await click('#term-build')

    // Roadmap modal, iPhone zoom, full-bleed vista image
    await click('#iphone [data-open="roadmap"]')
    assert.ok(await page.locator('#roadmap').isVisible())
    await key('Escape')
    await click('.phones')
    await zoomImage.evaluate((img) => img.decode())
    await click('#viewer .close')
    await page.locator('.vista-bg').scrollIntoViewIfNeeded()
    await imageReady('.vista-bg')

    // Search & FAQ
    await click('[data-open="finder"]')
    await page.fill('#query', '阅读笔记')
    await key('Enter')
    await page.waitForURL('**/#highlights')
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
  await click('.tile-hero .secondary')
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
    'Apple-design-analysis tokens, 18 widths, dual-theme, carousel, configurator studio, OSS utility grid, zoom, search, FAQ, demo editing and Markdown export',
  )
} finally {
  if (errors.length) console.error(errors)
  await browser.close()
}
