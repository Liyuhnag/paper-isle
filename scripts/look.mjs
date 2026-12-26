import { chromium } from 'playwright'
const browser = await chromium.launch()
const page = await browser.newPage()
page.on('pageerror', (e) => console.log('Error:', e))
page.on('console', (msg) => console.log(msg.text()))
for (const [width, height, id] of [
  [1440, 900, 'wide'],
  [1280, 800, 'laptop'],
  [390, 844, 'mobile'],
]) {
  await page.setViewportSize({ width, height })
  await page.goto(new URL('../index.html', import.meta.url).href)
  await page.waitForTimeout(260)
  await page.screenshot({ path: '/tmp/isle-' + id + '.png' })
}
await browser.close()
