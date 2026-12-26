import { mkdir, readFile, writeFile } from 'node:fs/promises'
const source = await readFile('index.html', 'utf8')
const fit = `function resize(){
  const host = document.getElementById('app')
  const width = host.clientWidth
  const s = width / 1280
  host.style.setProperty('--zoom',s)
  host.style.height = (930*s)+'px'
}
resize()
new ResizeObserver(resize).observe(document.getElementById('app'))`
let html = source
  .replaceAll(/@media ?\((min|max)-(width|height):\s*\d+px\)/g, '@media print')
  .replaceAll(/(?<![.])innerWidth/g, '1280')
  .replace(
    '</style>',
    `
body{overflow:visible}#app{overflow:hidden;position:relative}
#app .workspace{position:absolute;width:1280px;height:930px;transform:scale(var(--zoom));transform-origin:top left;--side-w:242px;--agent-w:314px;--side-pad:49px;--sans:"PingFang SC","Microsoft YaHei",var(--font-sans,sans-serif);--type:var(--sans);}

</style>`,
  )
  .replace('<body><div id="app"></div>', '<body><div id="app"></div><script>' + fit + '</script>')
// Show the picker at the viewer's native text size, without changing the normal launch state.
if (process.argv.includes('--directory')) {
  html = source
    .replace(
      '</style>',
      `
    #app .field,#app .caret{transition:none} #app{height:655px;position:relative;overflow:hidden;border-radius:var(--radius,10px)}
    #app .workspace{position:absolute;--sans:'PingFang SC','Microsoft YaHei',var(--font-sans,sans-serif);--type:var(--sans)}
    </style>`,
    )
    .replace(
      /<\/body>(?=\s*<\/html>\s*$)/,
      `<script>
      requestAnimationFrame(() => {
        document.querySelector('.more-trigger')?.click()
        requestAnimationFrame(() => {
          document.querySelector('.more-actions button')?.click()
          requestAnimationFrame(() => {
            const input = document.querySelector('#entry-name')
            if (!input) return
            Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set.call(input,'湖边的清晨')
            input.dispatchEvent(new Event('input',{bubbles:true}))
            document.querySelector('.directory-button')?.click()
          })
        })
      })
    </script></body>`,
    )
}
// Keep the tree interactive when the viewer is narrower than a desktop window.
if (['--sidebar', '--tree', '--project', '--note', '--yaml'].some((flag) => process.argv.includes(flag))) {
  const rowSelector = process.argv.includes('--project')
    ? '.project-switch'
    : process.argv.includes('--note')
      ? '.file.active'
      : '.folder'
  html = source
    .replace(
      '</style>',
      `
    #app{position:relative;height:${process.argv.includes('--sidebar') || process.argv.includes('--project') ? 688 : 656}px;overflow:hidden;border-radius:var(--radius,10px)}
    #app .workspace{position:absolute;--sans:'PingFang SC','Microsoft YaHei',var(--font-sans,sans-serif);--type:var(--sans)}
    </style>`,
    )
    .replace(
      /<\/body>(?=\s*<\/html>\s*$)/,
      `<script>
    requestAnimationFrame(() => {
      document.querySelector('[title="打开笔记侧栏"]')?.click()
      if (${process.argv.includes('--sidebar')}) return
      requestAnimationFrame(() => {
        if (${process.argv.includes('--yaml')}) {
          document.querySelector('.note-row .type-yaml')?.closest('button')?.click()
          if (innerWidth < 650) document.querySelector('[title="收起侧栏"]')?.click()
          if (${process.argv.includes('--new-note')}) {
            requestAnimationFrame(() => {
              document.querySelector('.more-trigger')?.click()
              requestAnimationFrame(() => document.querySelector('.more-actions button')?.click())
            })
          }
          return
        }
        const row = document.querySelector('${rowSelector}')
        if (!row) return
        const bounds = row.getBoundingClientRect()
        row.dispatchEvent(new MouseEvent('contextmenu',{bubbles:true,cancelable:true,button:2,
          clientX:bounds.right-26,clientY:bounds.bottom+1}))
        if (${process.argv.includes('--project')}) {
          requestAnimationFrame(() => document.querySelector('.tree-menu button:last-child')?.focus())
        }
      })
    })
    </script></body>`,
    )
}
await mkdir('dist', { recursive: true })
// The design specimen uses the real editor. Level guides remain visible for comparison.
const bold = process.argv.includes('--bold')
const emphasis = process.argv.includes('--emphasis')
const code = process.argv.includes('--code')
const inlineQuote = process.argv.includes('--inline-quote')
const richNote = process.argv.includes('--rich-note')
const headingQuote = process.argv.includes('--heading-quote')
const tableMenu = process.argv.includes('--table-menu')
const tableWidths = process.argv.includes('--table-widths')
const palette = process.argv.includes('--palette')
const storage = process.argv.includes('--storage')
const settings = process.argv.includes('--settings') || palette || storage
const themes = settings || process.argv.includes('--themes')
const aiBindings = process.argv.includes('--ai-bindings')
const bindings = process.argv.includes('--bindings') || aiBindings
const shortcuts = process.argv.includes('--shortcuts') || bindings
const headings =
  process.argv.includes('--headings') ||
  themes ||
  shortcuts ||
  emphasis ||
  code ||
  inlineQuote ||
  headingQuote ||
  richNote
if (process.argv.includes('--typography') || headings || tableMenu || tableWidths || bold) {
  const note = richNote
    ? '列表与图文'
    : headingQuote
      ? '标题与引用'
      : inlineQuote
        ? '行内代码与引用'
        : code
          ? '代码块示例'
          : shortcuts
            ? '标题与快捷命令'
            : 'Markdown 排版示例'
  const specimen = source
    .replace(
      '</style>',
      `
      ${storage ? '.storage-section .segments button,.settings-directory nav button{transition:none}' : ''}
      ${bold || emphasis || code || inlineQuote || palette || richNote ? '' : '#app .journal .heading::before {opacity:1}'}
      ${settings ? '' : '#app .workspace:not(:has(.settings-page)) {--side-pad:clamp(28px,7.4vw,60px)}'}
      </style>`,
    )
    .replace(
      /<\/body>(?=\s*<\/html>\s*$)/,
      `<script>
      requestAnimationFrame(() => {
        if (${bold}) {
          document.querySelector('[title="收起侧栏"]')?.click()
          document.querySelector('.agent-wrap:not(.hidden) [title="收起 Agent"]')?.click()
          return
        }
        document.querySelector('[title="打开笔记侧栏"]')?.click()
        requestAnimationFrame(() => {
          if (${settings}) {
            document.querySelector('.library-foot button')?.click()
            if (${storage}) requestAnimationFrame(()=>{
              const menu=document.querySelector('#settings-directory nav')
              const item=[...menu.querySelectorAll('button')].find(b=>b.textContent==='图片存储')
              document.querySelector('.storage-section .segments button:last-child')?.click()
              requestAnimationFrame(()=>item?.click())
            })
            if (${palette}) requestAnimationFrame(() => document.querySelector('.palette-entry')?.click())
            return
          }
          document.querySelector('[title="项目 · 个人笔记"]')?.click()
          requestAnimationFrame(() => {
            document.querySelector('button[title="个人笔记/${note}.md"]')?.click()
            document.querySelector('[title="收起侧栏"]')?.click()
            document.querySelector('.agent-wrap:not(.hidden) [title="收起 Agent"]')?.click()
            if (${code}) {
              requestAnimationFrame(() => requestAnimationFrame(() => {
                document.querySelectorAll('.code-toggle')[1]?.click()
              }))
              return
            }
            if (${shortcuts}) {
              requestAnimationFrame(() => {
                const editor = document.querySelector('.cm-content')
                editor.focus({preventScroll:true})
                window.getSelection().collapse(editor.lastElementChild,0)
                requestAnimationFrame(() => {
                  document.querySelector('[aria-label="${aiBindings ? 'AI' : 'Markdown'} 快捷命令"]')?.click()
                  if (${bindings}) requestAnimationFrame(() => document.querySelector('[aria-label="快捷命令设置"]')?.click())
                })
              })
            } else if (${themes}) {
              requestAnimationFrame(() => {
                document.querySelector('.more-trigger')?.click()
                requestAnimationFrame(() => document.querySelector('.more-actions button:last-child')?.click())
              })
            }
            if (${headings}) return
            requestAnimationFrame(() => {
              if (${tableWidths}) {
                document.querySelector('.column-resizer')?.focus({preventScroll:true})
                return
              }
              if (${tableMenu}) {
                const cell = document.querySelector('.md-table tbody tr:nth-child(2) td:nth-child(2)')
                if (!cell) return
                const rect = cell.getBoundingClientRect()
                cell.dispatchEvent(new MouseEvent('contextmenu', {
                  bubbles:true, cancelable:true, button:2,
                  clientX:rect.left+rect.width/2, clientY:rect.top+rect.height/2,
                }))
                return
              }
              const cell = document.querySelector('.md-table tbody tr:nth-child(2) td:last-child')
              if (!cell) return
              cell.focus({preventScroll:true})
              window.getSelection().collapse(cell.firstChild, 3)
            })
          })
        })
      })
      </script></body>`,
    )
  const [name] = [
    ['rich-note', richNote],
    ['bold', bold],
    ['code', code],
    ['inline-quote', inlineQuote],
    ['heading-quote', headingQuote],
    ['emphasis', emphasis],
    ['ai-settings', aiBindings],
    ['shortcut-settings', bindings],
    ['shortcuts', shortcuts],
    ['palette', palette],
    ['storage', storage],
    ['settings', settings],
    ['themes', themes],
    ['headings', headings],
    ['table-widths', tableWidths],
    ['table-menu', tableMenu],
    ['typography', true],
  ].find(([, enabled]) => enabled)
  await writeFile('dist/' + name + '.html', specimen)
  html = specimen.replace(
    '</style>',
    `
    #app{position:relative;height:${richNote ? 1370 : storage ? 794 : palette ? 850 : inlineQuote ? 750 : code ? 880 : emphasis ? 948 : headings && !themes ? 910 : 838}px;overflow:hidden;border-radius:var(--radius,10px)}
    #app .workspace{position:absolute}
    @media (max-width:580px){#app{height:${storage ? 1080 : 960}px}}
    </style>`,
  )
}
// Only the chat sample uses a subset. All standalone documents embed the complete typeface.
const sampleFont = await readFile('assets/fonts/LXGWWenKai-preview.woff2', 'base64')
html = html.replace(/data:font\/woff2;base64,[A-Za-z\d+/=]+/, 'data:font/woff2;base64,' + sampleFont)
await writeFile('dist/inline.html', html)
