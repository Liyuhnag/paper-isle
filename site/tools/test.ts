// Validate the built landing page and its independent browser demo.
import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { resolve } from 'node:path'
import { chromium, type BrowserContext } from 'playwright'

declare global {
  interface Window {
    played: string[]
  }
}
const target = process.argv[2]
const live = target === '--live'
const directory = live ? '' : target || 'dist/site'
const base = 'https://liyuhnag.github.io/paper-isle/'
const errors: string[] = []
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
async function serveSite(browserContext: BrowserContext) {
  if (live) return
  await browserContext.route('**/*', async (route) => {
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
await serveSite(context)
const page = await context.newPage()
context.setDefaultTimeout(live ? 30000 : 7000)

const click = (selector: string) => page.locator(selector).click()
const scrollTo = (selector: string) =>
  page
    .locator(selector)
    .evaluate((element) => element.scrollIntoView({ block: 'center', behavior: 'instant' }))

try {
  await page.addInitScript(() => {
    window.played = []
    document.addEventListener('animationstart', (event) => window.played.push(event.animationName))
  })
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto(base)
  assert.equal(await page.locator('h1').textContent(), '让写代码的 AI，做你的编辑。')
  assert.match(await page.locator('.hero-sub').innerText(), /⌘ J.*Codex.*Claude Code/)
  assert.match(await page.locator('.hero-kicker').innerText(), /本地 Markdown.*拼音/)
  assert.equal(await page.locator('.answer').textContent(), await page.locator('.edited-title').textContent())
  assert.equal(
    await page.locator('.edited-title').textContent(),
    await page.locator('.paper-title').textContent(),
  )
  assert.equal(await page.locator('main button, dialog, input, select, textarea').count(), 0)
  assert.match(await page.locator('#iphone .label').innerText(), /尚未发布/)
  assert.deepEqual(
    await page
      .locator('a[href^="#"], use')
      .evaluateAll((elements) =>
        elements
          .map((el) => el.getAttribute('href'))
          .filter((href) => !href || !document.getElementById(href.slice(1))),
      ),
    [],
  )
  const downloads = await page
    .locator('a[href$=".zip"]')
    .evaluateAll((links) => links.map((a) => (a as HTMLAnchorElement).href))
  assert.equal(downloads.length, 3)
  assert.equal(new Set(downloads).size, 1)
  assert.ok(downloads[0].endsWith('/v0.3.0/Paper-Isle-v0.3.0-macOS-arm64.zip'))
  const demoLinks = await page
    .locator('a.secondary')
    .evaluateAll((links) => links.map((a) => (a as HTMLAnchorElement).href))
  assert.deepEqual(demoLinks, [base + 'demo/index.html', base + 'demo/index.html'])
  const share = await page.locator('meta[property="og:image"]').getAttribute('content')
  assert.deepEqual(
    await page.evaluate(async (src) => {
      const img = new Image()
      img.src = src!
      await img.decode()
      return [img.naturalWidth, img.naturalHeight]
    }, share),
    [1200, 630],
  )

  // Hero content, navigation and the animated plane should be visible after entry.
  const tokens = await page.evaluate(() => {
    const cs = (sel: string) => getComputedStyle(document.querySelector(sel)!)
    return [
      cs('h1').fontSize,
      cs('h1').fontWeight,
      cs('body').fontSize,
      cs('body').fontWeight,
      cs('.pill.store-hero').backgroundColor,
    ]
  })
  assert.deepEqual(tokens, ['56px', '600', '17px', '400', 'rgb(0, 102, 204)'])
  await page.waitForFunction(() => window.played.includes('glide'))
  await page.waitForFunction(() => window.played.includes('replace-title'))
  await page.evaluate(() =>
    Promise.all(
      document
        .getAnimations()
        .filter((a) => a.effect?.getTiming().iterations !== Infinity)
        .map((a) => a.finished),
    ),
  )
  assert.equal(
    await page.evaluate(() => {
      const flight = document.querySelector('.flight')!.getBoundingClientRect()
      const plane = document.querySelector('.plane')!.getBoundingClientRect()
      return plane.right <= flight.right && plane.top >= flight.top && plane.width > 0
    }),
    true,
  )
  const sequence = await page.evaluate(() =>
    window.played.filter((name) =>
      ['select-title', 'drag', 'enter-chat', 'write', 'choose', 'replace-title'].includes(name),
    ),
  )
  assert.deepEqual(sequence, ['select-title', 'drag', 'enter-chat', 'write', 'choose', 'replace-title'])
  assert.equal(await page.locator('.draft-title').evaluate((el) => getComputedStyle(el).opacity), '0')
  assert.equal(await page.locator('.applied').evaluate((el) => getComputedStyle(el).opacity), '1')

  for (const [id, expected] of [
    ['project', 'strike'],
    ['highlights', 'cell'],
    ['agent', 'beacon'],
    ['files', 'file-in'],
    ['iphone', 'fan'],
  ]) {
    await click('.chapters a[href="#' + id + '"]')
    await page.waitForURL('**/#' + id)
    await page.waitForFunction((anchor) => {
      const section = document.getElementById(anchor)
      return (
        !!section &&
        Math.abs(section.getBoundingClientRect().top - 52) < 2 &&
        !section.querySelector('.waiting')
      )
    }, id)
    await page.waitForFunction((animation) => window.played.includes(animation), expected)
  }
  await scrollTo('#start')
  await page.waitForFunction(() => window.played.includes('seal'))
  await page.evaluate(() =>
    Promise.all([...document.images].map((img) => (img as HTMLImageElement).decode())),
  )
  assert.equal(await page.evaluate(() => window.played.filter((name) => name === 'slash').length), 1)

  await page.emulateMedia({ reducedMotion: 'reduce' })
  await page.waitForFunction(() => !document.querySelector('.waiting, .entered, .scene-effects'))
  assert.equal(await page.locator('.phones img').count(), 1)
  for (const width of [
    320, 360, 375, 390, 420, 480, 481, 640, 641, 734, 768, 833, 834, 900, 1024, 1068, 1069, 1280, 1440, 1920,
  ]) {
    await page.setViewportSize({ width, height: 844 })
    const layout = await page.evaluate(() => {
      const nav = document.querySelector<HTMLElement>('.topbar')!
      // The rotated stationery behind the sheet extends into the gutter by design.
      const overflow = [
        ...document.querySelectorAll(
          '.topbar, .story, .change, .paper, .cta-row, .foot-row, .mac, .live-title, .assistant-pane',
        ),
      ]
        .filter((el) => el.scrollWidth > el.clientWidth + 1)
        .map((el) => el.className)
      const box = (query: string) => document.querySelector(query)!.getBoundingClientRect()
      const clipped = ['.edited-title', '.request', '.answer', '.applied'].filter((selector) => {
        const el = box(selector)
        const frame = box('.editor-frame')
        return el.left < frame.left || el.right > frame.right || el.bottom > frame.bottom
      })
      return [document.documentElement.scrollWidth, nav.offsetHeight, overflow, clipped]
    })
    assert.deepEqual(layout, [width, 52, [], []], String(width))
    assert.equal(await page.locator('.chapters').isVisible(), width > 833)
    assert.equal(await page.locator('.tile-hero .secondary').isVisible(), true)
  }
  await page.setViewportSize({ width: 390, height: 844 })
  for (const colorScheme of ['dark', 'light'] as const) {
    await page.emulateMedia({ colorScheme })
    await page.reload()
    await page.waitForFunction(
      (theme) => document.querySelector<HTMLImageElement>('.mac img')!.currentSrc.includes('editor-' + theme),
      colorScheme,
    )
    await page.locator('.mac img').evaluate((img) => (img as HTMLImageElement).decode())
    assert.equal(await page.locator('.waiting').count(), 0)
    assert.equal(await page.evaluate(() => document.getAnimations().length), 0)
    assert.equal(await page.locator('.typeset table').isVisible(), true)
    assert.equal(await page.locator('.typing').isVisible(), false)
    assert.equal(await page.locator('.applied').evaluate((el) => getComputedStyle(el).opacity), '1')
    assert.equal(await page.locator('.revision').isVisible(), true)
  }

  // The full story and both calls to action remain available without JavaScript.
  const staticContext = await browser.newContext({ javaScriptEnabled: false })
  await serveSite(staticContext)
  const staticPage = await staticContext.newPage()
  await staticPage.goto(base)
  assert.equal(await staticPage.locator('.revision').isVisible(), true)
  assert.equal(await staticPage.locator('#start .store-hero').isVisible(), true)
  await staticContext.close()

  await page.setViewportSize({ width: 1280, height: 840 })
  await click('header .brand')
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
    '20 widths, edit animation sequence, chapter effects, navigation, images, dark/light, reduced motion, no JS, browser editing and Markdown export',
  )
} finally {
  if (errors.length) console.error(errors)
  await browser.close()
}
