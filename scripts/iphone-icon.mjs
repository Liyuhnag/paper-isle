// Export the existing Paper Isle vector for iOS. SpringBoard supplies the mask,
// so the paper must fill the square without the Mac icon's shadow or inset.
import assert from 'node:assert/strict'
import { readFile, writeFile } from 'node:fs/promises'
import { chromium } from 'playwright'

const svg = await readFile(new URL('../src-tauri/icons/paper-isle.svg', import.meta.url), 'utf8')
const target = new URL('../ios/PaperIsle/Assets.xcassets/AppIcon.appiconset/Icon.png', import.meta.url)
const browser = await chromium.launch()
try {
  const page = await browser.newPage({ viewport: { width: 1024, height: 1024 } })
  await page.setContent('<style>body { margin: 0 } svg { display: block }</style>' + svg)
  await page.locator('svg').evaluate((icon) => {
    const paper = icon.querySelector('rect[fill="url(#paper)"]')
    const { x, y, width, height } = paper.getBBox()
    icon.setAttribute('viewBox', [x, y, width, height].join(' '))
    paper.removeAttribute('rx')
    paper.removeAttribute('stroke')
    icon.querySelectorAll(':scope > rect').forEach((rect) => {
      if (rect !== paper) rect.remove()
    })
  })
  const png = await page.screenshot()
  // PNG IHDR color type 2 is RGB with no alpha channel.
  assert.equal(png[25], 2)
  await writeFile(target, png)
} finally {
  await browser.close()
}
