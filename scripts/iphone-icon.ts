// SpringBoard applies its own mask. Fill the canvas with the paper, without the Mac inset or shadow.
import assert from 'node:assert/strict'
import { readFile, writeFile } from 'node:fs/promises'
import { fileURLToPath } from 'node:url'
import sharp from 'sharp'

const source = new URL('../src-nsh/icons/paper-isle.svg', import.meta.url)
const destination = new URL('../ios/PaperIsle/Assets.xcassets/AppIcon.appiconset/Icon.png', import.meta.url)
const svg = await readFile(source, 'utf8')
const paper = svg.match(
  /<rect x="(\d+)" y="(\d+)" width="(\d+)" height="(\d+)"[^>]*fill="url\(#paper\)"[^>]*\/>/,
)
assert(paper, '找不到纸张背景')
const square = svg
  .replace(/viewBox="[^"]+"/, 'viewBox="' + paper.slice(1).join(' ') + '"')
  .replace(/<rect [^>]+\/>/g, (rect) =>
    rect === paper[0] ? rect.replace(/ (?:rx|stroke|stroke-width)="[^"]+"/g, '') : '',
  )
const png = await sharp(Buffer.from(square)).resize(1024, 1024).removeAlpha().png().toBuffer()
assert.equal(png[25], 2)
await writeFile(process.argv[2] ?? fileURLToPath(destination), png)
