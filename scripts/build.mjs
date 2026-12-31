import { build } from 'esbuild'
import { readFile, writeFile, rename, mkdir } from 'node:fs/promises'

const desktop = process.argv.includes('--desktop')
// Keeping unchanged assets in place avoids rebuilding the Rust bundle on every test.
async function writeAsset(path, contents) {
  const previous = await readFile(path).catch((error) => {
    if (error.code !== 'ENOENT') throw error
  })
  if (previous?.equals(Buffer.from(contents))) return
  const temporary = path + '.' + process.pid + '.tmp'
  await writeFile(temporary, contents)
  await rename(temporary, path)
}
const result = await build({
  entryPoints: ['src/app.jsx'],
  bundle: true,
  write: false,
  format: 'iife',
  target: 'es2022',
  jsx: 'automatic',
  minify: true,
  legalComments: 'inline',
  loader: { '.webp': 'dataurl', '.md': 'text' },
  define: { 'process.env.NODE_ENV': '"production"', __DESKTOP__: String(desktop) },
})
const css =
  (await readFile('src/style.css', 'utf8')) +
  '\n' +
  (desktop ? (await readFile('src/agent-options.css', 'utf8')) + '\n' : '') +
  (desktop ? (await readFile('src/phone-settings.css', 'utf8')) + '\n' : '') +
  (await readFile('src/markdown.css', 'utf8')) +
  '\n' +
  (await readFile('src/palette.css', 'utf8')) +
  '\n' +
  (await readFile('assets/palette/heading-icons.css', 'utf8'))
const font = 'assets/fonts/LXGWWenKai-Regular.woff2'
const wenkai = desktop ? 'wenkai.woff2' : 'data:font/woff2;base64,' + (await readFile(font, 'base64'))
if (desktop) {
  await mkdir('dist/desktop', { recursive: true })
  await writeAsset('dist/desktop/wenkai.woff2', await readFile(font))
  await writeAsset('dist/desktop/editor.js', result.outputFiles[0].contents)
}
const licenses = await Promise.all(
  [
    'assets/fonts/OFL.txt',
    'assets/palette/LICENSE',
    'assets/palette/Everforest-LICENSE',
    'assets/palette/Lucide-LICENSE',
    'node_modules/pinyin-pro/LICENSE',
    ...(desktop ? ['node_modules/qrcode.react/LICENSE'] : []),
  ].map((path) => readFile(path, 'utf8')),
)
const html = `<!doctype html>
<html lang="zh-CN">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>纸屿 · Markdown 编辑器</title>
<!-- ${licenses.join('\n')} -->
<style>
@font-face {
  font-family: 'LXGW WenKai';
  src: url(${wenkai}) format('woff2');
  font-weight: 400;
  font-display: swap;
}
${css}</style>
</head>
<body><div id="app"></div>
${desktop ? '<script src="editor.js"></script>' : `<script>${result.outputFiles[0].text.replaceAll(/<\/script/gi, '<\\/script')}</script>`}
</body>
</html>`
const output = desktop ? 'dist/desktop/index.html' : 'index.html'
await writeAsset(output, html)
