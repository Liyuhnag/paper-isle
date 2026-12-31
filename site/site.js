const doc = globalThis.document
const $ = (selector) => doc.querySelector(selector)
const all = (selector) => Array.from(doc.querySelectorAll(selector))
const reducedMotion = () => globalThis.matchMedia('(prefers-reduced-motion: reduce)').matches

/* Toast Notification */
const toast = $('#toast')
let toastTimer
function notify(message) {
  if (!toast) return
  toast.textContent = message
  toast.classList.add('show')
  globalThis.clearTimeout(toastTimer)
  toastTimer = globalThis.setTimeout(() => toast.classList.remove('show'), 2000)
}

/* Light / Dark Theme with Circular View Transition Ripple */
const themeBtn = $('#theme-toggle')
const themeMeta = $('#theme-meta')
let manualPaperTheme = false

function syncPaperFinish(dark) {
  if (manualPaperTheme) return
  const stage = $('#paper-stage')
  if (!stage) return
  const target = dark ? 'ink' : 'wisteria'
  const btn = doc.querySelector(`.finish-chip[data-paper="${target}"]`)
  if (!btn) return
  stage.dataset.paperTheme = target
  all('.finish-chip').forEach((d) => d.setAttribute('aria-pressed', String(d === btn)))
  const cap = $('#finish-caption')
  if (cap) cap.textContent = btn.dataset.label
}

function applyTheme(theme, persist) {
  const dark = theme === 'dark'
  doc.documentElement.dataset.theme = dark ? 'dark' : 'light'
  syncPaperFinish(dark)
  if (themeMeta) themeMeta.content = dark ? '#000000' : '#ffffff'
  if (themeBtn) {
    themeBtn.setAttribute('aria-pressed', String(dark))
    themeBtn.setAttribute('aria-label', dark ? '切换到浅色模式' : '切换到深色模式')
    themeBtn.querySelector('use').setAttribute('href', dark ? '#sun' : '#moon')
  }
  if (persist) {
    try {
      globalThis.localStorage.setItem('paper-isle-theme', dark ? 'dark' : 'light')
    } catch {}
  }
}
applyTheme(doc.documentElement.dataset.theme === 'dark' ? 'dark' : 'light', false)

function toggleTheme(originEvent) {
  const next = doc.documentElement.dataset.theme === 'dark' ? 'light' : 'dark'
  const commit = () => applyTheme(next, true)
  if (!doc.startViewTransition || reducedMotion()) {
    commit()
    notify(next === 'dark' ? '已切换到深色模式' : '已切换到浅色模式')
    return
  }
  const rect = themeBtn?.getBoundingClientRect()
  const x = originEvent?.clientX || (rect ? rect.left + rect.width / 2 : globalThis.innerWidth - 60)
  const y = originEvent?.clientY || (rect ? rect.top + rect.height / 2 : 26)
  const radius = Math.hypot(
    Math.max(x, globalThis.innerWidth - x),
    Math.max(y, globalThis.innerHeight - y),
  )
  const transition = doc.startViewTransition(commit)
  transition.ready.then(() => {
    doc.documentElement.animate(
      { clipPath: [`circle(0px at ${x}px ${y}px)`, `circle(${radius}px at ${x}px ${y}px)`] },
      { duration: 480, easing: 'cubic-bezier(0.22, 1, 0.36, 1)', pseudoElement: '::view-transition-new(root)' },
    )
  })
  notify(next === 'dark' ? '已切换到深色模式' : '已切换到浅色模式')
}
themeBtn?.addEventListener('click', (event) => toggleTheme(event))

/* Mobile Navigation */
const menu = $('#open-menu')
function openMenu(show) {
  menu.setAttribute('aria-expanded', String(show))
  menu.setAttribute('aria-label', show ? '关闭导航菜单' : '打开导航菜单')
  menu.querySelector('use').setAttribute('href', show ? '#x' : '#menu')
}
menu.addEventListener('click', () => openMenu(menu.getAttribute('aria-expanded') !== 'true'))
doc.addEventListener('click', (event) => {
  if (!menu.contains(event.target) && menu.getAttribute('aria-expanded') === 'true') openMenu(false)
})
doc.addEventListener('keydown', (event) => {
  if (event.key === 'Escape' && menu.getAttribute('aria-expanded') === 'true') {
    openMenu(false)
    menu.focus()
  }
})
globalThis.matchMedia('(min-width:834px)').addEventListener('change', () => openMenu(false))

/* Subtle Hero 3D Cursor Tilt (no decorative gradients) */
const macTilt = $('#mac-tilt')
if (macTilt && globalThis.matchMedia('(pointer: fine)').matches) {
  macTilt.addEventListener('pointermove', (event) => {
    if (reducedMotion()) return
    const rect = macTilt.getBoundingClientRect()
    const px = (event.clientX - rect.left) / rect.width
    const py = (event.clientY - rect.top) / rect.height
    const rx = (0.5 - py) * 5.5
    const ry = (px - 0.5) * 7.5
    macTilt.style.transform = `rotateX(${rx.toFixed(2)}deg) rotateY(${ry.toFixed(2)}deg) translateY(-2px)`
  })
  macTilt.addEventListener('pointerleave', () => {
    macTilt.style.transform = ''
  })
}

/* Panoramic Highlights Carousel */
const track = $('#gallery-track')
const cards = all('.gal-card')
const dots = all('#gallery-dots .dot')
const prevBtn = $('#gal-prev')
const nextBtn = $('#gal-next')
let currentSlide = 0

function updateCarouselUI(index) {
  currentSlide = Math.max(0, Math.min(cards.length - 1, index))
  dots.forEach((dot, i) => dot.setAttribute('aria-selected', String(i === currentSlide)))
  if (prevBtn) prevBtn.disabled = currentSlide === 0
  if (nextBtn) nextBtn.disabled = currentSlide === cards.length - 1
}

function goSlide(index) {
  const target = Math.max(0, Math.min(cards.length - 1, index))
  const card = cards[target]
  if (!card || !track) return
  const pad = parseFloat(globalThis.getComputedStyle(track).paddingLeft) || 24
  track.scrollTo({ left: card.offsetLeft - pad, behavior: reducedMotion() ? 'auto' : 'smooth' })
  updateCarouselUI(target)
}

prevBtn?.addEventListener('click', () => goSlide(currentSlide - 1))
nextBtn?.addEventListener('click', () => goSlide(currentSlide + 1))
dots.forEach((dot, i) => dot.addEventListener('click', () => goSlide(i)))

if (track) {
  let scrollRaf
  track.addEventListener('scroll', () => {
    globalThis.cancelAnimationFrame(scrollRaf)
    scrollRaf = globalThis.requestAnimationFrame(() => {
      const pad = parseFloat(globalThis.getComputedStyle(track).paddingLeft) || 24
      const left = track.scrollLeft + pad
      let best = 0
      let minDist = Infinity
      cards.forEach((card, i) => {
        const dist = Math.abs(card.offsetLeft - left)
        if (dist < minDist) {
          minDist = dist
          best = i
        }
      })
      updateCarouselUI(best)
    })
  }, { passive: true })
  updateCarouselUI(0)
}

/* Interactive Paper Studio (configurator-option-chip + streaming rewrite + slash) */
const stage = $('#paper-stage')
if (stage) {
  const finishChips = all('.finish-chip')
  const finishCaption = $('#finish-caption')
  const studioDoc = $('#studio-doc')
  const studioCtx = $('#studio-ctx')
  const btnCtx = $('#btn-ctx')
  const btnPolish = $('#btn-polish')
  const reviewBox = $('#inline-review')
  const reviewText = $('#review-text')
  const reviewStatus = $('#review-status')
  const sentence = $('#paper-sentence')
  const paperSlot = $('#paper-slot')
  const slashPills = all('.slash-pill')

  finishChips.forEach((chip) => {
    chip.addEventListener('click', () => {
      manualPaperTheme = true
      finishChips.forEach((d) => d.setAttribute('aria-pressed', String(d === chip)))
      stage.dataset.paperTheme = chip.dataset.paper
      finishCaption.textContent = chip.dataset.label
    })
  })

  btnCtx.addEventListener('click', () => {
    const showCtx = studioCtx.hidden
    studioCtx.hidden = !showCtx
    studioDoc.hidden = showCtx
    btnCtx.setAttribute('aria-pressed', String(showCtx))
    btnCtx.textContent = showCtx ? '返回文稿' : '上下文 JSON'
  })

  const originalSentence = '等一场日落，再看清晨的第一缕光落在雪山上。'
  const rewrites = [
    '看暮色落进松林，再等清晨的第一缕光照亮雪山。',
    '在湖岸守一场暮色，翌日迎着第一束晨光看雪山醒来。',
    '慢慢等日落沉进山谷，清晨推开门就能望见雪线泛金。',
  ]
  let rewriteIdx = 0
  let streamTimer

  function streamRewrite(idx) {
    globalThis.clearInterval(streamTimer)
    studioCtx.hidden = true
    studioDoc.hidden = false
    btnCtx.setAttribute('aria-pressed', 'false')
    btnCtx.textContent = '上下文 JSON'
    reviewBox.hidden = false
    const full = rewrites[idx]
    if (reducedMotion()) {
      reviewText.textContent = full
      reviewStatus.textContent = 'Codex · 只读建议'
      return
    }
    let pos = 0
    reviewText.textContent = ''
    reviewText.classList.add('streaming')
    reviewStatus.textContent = 'Codex 流式生成中…'
    streamTimer = globalThis.setInterval(() => {
      pos += 2
      reviewText.textContent = full.slice(0, pos)
      if (pos >= full.length) {
        globalThis.clearInterval(streamTimer)
        reviewText.textContent = full
        reviewText.classList.remove('streaming')
        reviewStatus.textContent = 'Codex · 只读建议'
      }
    }, 26)
  }

  btnPolish.addEventListener('click', () => {
    if (sentence.classList.contains('accepted')) {
      sentence.textContent = originalSentence
      sentence.classList.remove('accepted')
    }
    streamRewrite(rewriteIdx)
  })

  $('#review-next').addEventListener('click', () => {
    rewriteIdx = (rewriteIdx + 1) % rewrites.length
    streamRewrite(rewriteIdx)
  })

  $('#review-accept').addEventListener('click', () => {
    globalThis.clearInterval(streamTimer)
    reviewText.classList.remove('streaming')
    sentence.textContent = rewrites[rewriteIdx]
    sentence.classList.add('accepted')
    reviewBox.hidden = true
    notify('已采纳改写建议，按 ⌘ S 才会写回本地文件')
  })

  $('#review-cancel').addEventListener('click', () => {
    globalThis.clearInterval(streamTimer)
    reviewBox.hidden = true
  })

  const blocks = {
    quote: '<blockquote class="paper-quote">把周末交给山野，去听风穿过松林的声音。</blockquote>',
    h2: '<h4 class="paper-h2">傍晚沿着河岸散步</h4>',
    table:
      '<table class="paper-table"><thead><tr><th>地点</th><th>随笔要点</th></tr></thead><tbody><tr><td>鸭川河岸</td><td>雨后风很轻，白鹭在浅水里等鱼</td></tr><tr><td>旧书店</td><td>挑一张明信片夹进书页</td></tr></tbody></table>',
    code: '<pre class="paper-code mono">$ shasum -a 256 -c Paper-Isle-v0.2.0-macOS-arm64.zip.sha256\nPaper-Isle-v0.2.0-macOS-arm64.zip: OK</pre>',
  }
  slashPills.forEach((pill) => {
    pill.addEventListener('click', () => {
      studioCtx.hidden = true
      studioDoc.hidden = false
      btnCtx.setAttribute('aria-pressed', 'false')
      btnCtx.textContent = '上下文 JSON'
      slashPills.forEach((p) => p.classList.toggle('active', p === pill))
      paperSlot.innerHTML = blocks[pill.dataset.cmd]
    })
  })
}

/* Interactive iPhone 3-Screen Focus */
const phonesWrap = $('#phones-wrap')
const phoneSteps = all('.phone-step')
function focusPhone(index) {
  if (!phonesWrap) return
  phonesWrap.dataset.focus = String(index)
  phoneSteps.forEach((btn, i) => btn.classList.toggle('active', i === index))
}
phoneSteps.forEach((btn, i) => {
  btn.addEventListener('click', () => focusPhone(i))
  btn.addEventListener('mouseenter', () => focusPhone(i))
})

/* Open-Source Terminal Command Switcher */
const termTabs = all('.term-tab')
const termCode = $('#term-code')
const termCopy = $('#term-copy')
let currentCommand = termTabs[0]?.dataset.cmd || ''

async function copyText(text) {
  try {
    await globalThis.navigator.clipboard.writeText(text)
  } catch {
    const area = doc.createElement('textarea')
    area.value = text
    doc.body.appendChild(area)
    area.select()
    doc.execCommand('copy')
    area.remove()
  }
}

termTabs.forEach((tab) => {
  tab.addEventListener('click', () => {
    termTabs.forEach((t) => t.setAttribute('aria-selected', String(t === tab)))
    currentCommand = tab.dataset.cmd
    termCode.textContent = currentCommand
  })
})

termCopy?.addEventListener('click', async () => {
  await copyText(currentCommand)
  const label = termCopy.textContent
  termCopy.textContent = '已复制'
  notify('已复制命令到剪贴板')
  globalThis.setTimeout(() => {
    termCopy.textContent = label
  }, 1400)
})

/* Command Palette & Search (⌘K) */
const finder = $('#finder')
const query = $('#query')
const results = $('#results')
let activeHit = 0

const paletteItems = [
  { text: '切换浅色 / 深色主题', action: 'theme', tags: 'theme dark light 主题 黑白 夜间 日间', kind: '命令' },
  { text: '复制源码克隆命令 (git clone)', action: 'copy-clone', tags: 'git clone npm 源码 构建 命令', kind: '命令' },
  { text: '下载 Mac 版与安装说明', url: '#install', tags: 'macOS Apple 芯片 安装包 校验 签名', kind: '文档' },
  { text: '开源路线图与原生性能架构', url: '#opensource', tags: 'git clone npm rust tauri electron 性能 编译 校验 开发版', kind: '开源' },
  { text: '在线体验纸屿', url: 'demo/', tags: '试用 演示 网页 Markdown', kind: '演示' },
  { text: '比 Typora 更丝滑的写作与选区 AI', url: '#highlights', slide: 0, tags: 'typora 丝滑 写作 体感 润色 选区 Codex Claude Code', kind: '亮点' },
  { text: '本机编程 Agent 协作推敲', url: '#highlights', slide: 1, tags: 'Codex Claude Code Agent 改稿 润色 stdio 只读', kind: '亮点' },
  { text: '无感 Markdown 即时排版', url: '#highlights', slide: 2, tags: '排版 编辑 源码 拼音 斜杠 表格 大纲', kind: '亮点' },
  { text: '沉浸阅读与无痕笔记（开发版）', url: '#highlights', slide: 3, tags: '划线 想法 阅读笔记 PDF TXT 微信读书', kind: '亮点' },
  { text: '四套纸面与 / 命令试玩', url: '#studio', tags: '紫藤 墨色 书页 极简 上下文 JSON 试玩', kind: '互动' },
  { text: 'iPhone 与跨设备读写计划', url: '#iphone', tags: 'EPUB 书架 读书 同步 手机 离线 Cloudflare', kind: '规划' },
  { text: '文件保存与隐私', url: '#files', tags: 'Markdown 本地 文件夹 账号', kind: '问答' },
  { text: '接入本机 Agent', url: '#agent', tags: 'AI 账户 权限 Codex Claude', kind: '问答' },
  { text: '使用指南', url: $('#guide-link').href, tags: '教程 文档 帮助', kind: '外链' },
  { text: '版本记录', url: $('#releases-link').href, tags: '版本 更新 日志', kind: '外链' },
  { text: 'GitHub 仓库', url: $('#repo-link').href, tags: '代码 源码 开源', kind: '外链' },
  { text: '反馈问题', url: $('#issue-link').href, tags: '建议 帮助 支持 Issue', kind: '外链' },
]

function highlightHit(idx) {
  const nodes = Array.from(results.children)
  if (!nodes.length) return
  activeHit = (idx + nodes.length) % nodes.length
  nodes.forEach((node, i) => node.classList.toggle('is-active', i === activeHit))
}

function search() {
  const words = query.value.toLowerCase().trim().split(/\s+/)
  const matches = words[0]
    ? paletteItems.filter((item) =>
        words.every((word) => (item.text + ' ' + item.tags).toLowerCase().includes(word)),
      )
    : paletteItems.slice(0, 7)
  $('#count').textContent = words[0]
    ? matches.length
      ? matches.length + ' 条结果'
      : '没有找到相关内容，请试试「主题」「源码」或「安装」。'
    : '命令与快速访问'
  results.replaceChildren(
    ...matches.map((item) => {
      const el = doc.createElement(item.action ? 'button' : 'a')
      if (item.action) {
        el.type = 'button'
        el.dataset.action = item.action
      } else {
        el.href = item.url
        if (item.slide !== undefined) el.dataset.slide = String(item.slide)
      }
      el.innerHTML = `<span class="hit-main">${item.text}</span><span class="hit-kind mono">${item.kind}</span>`
      return el
    }),
  )
  activeHit = 0
  highlightHit(0)
}

function openFinder() {
  query.value = ''
  search()
  finder.showModal()
}

query.addEventListener('input', search)
query.addEventListener('keydown', (event) => {
  if (event.isComposing) return
  if (event.key === 'ArrowDown') {
    event.preventDefault()
    highlightHit(activeHit + 1)
  } else if (event.key === 'ArrowUp') {
    event.preventDefault()
    highlightHit(activeHit - 1)
  } else if (event.key === 'Enter') {
    event.preventDefault()
    results.children[activeHit]?.click()
  }
})

results.addEventListener('click', async (event) => {
  const btn = event.target.closest('button[data-action]')
  if (!btn) return
  finder.close()
  if (btn.dataset.action === 'theme') {
    toggleTheme()
  } else if (btn.dataset.action === 'copy-clone') {
    await copyText('git clone https://github.com/Liyuhnag/paper-isle.git && cd paper-isle && npm ci && npm start')
    notify('已复制源码构建命令到剪贴板')
  }
})

doc.addEventListener('keydown', (event) => {
  if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'k') {
    event.preventDefault()
    if (finder.open) finder.close()
    else openFinder()
  }
})

doc.addEventListener('click', (event) => {
  const link = event.target.closest('a')
  if (!link) return
  if (finder.open) finder.close()
  if (link.dataset.slide !== undefined) goSlide(Number(link.dataset.slide))
  const target = doc.getElementById(link.hash.slice(1))
  if (target?.tagName === 'DETAILS') target.open = true
})
const selected = doc.getElementById(globalThis.location.hash.slice(1))
if (selected?.tagName === 'DETAILS') selected.open = true
for (const opener of all('[data-open]')) {
  opener.addEventListener('click', () => {
    const dialog = doc.getElementById(opener.dataset.open)
    if (dialog === finder) openFinder()
    else dialog.showModal()
  })
}
for (const dialog of all('dialog')) {
  dialog.querySelector('[data-close]').addEventListener('click', () => dialog.close())
  dialog.addEventListener('click', (event) => {
    if (event.target !== dialog) return
    const rect = dialog.getBoundingClientRect()
    if (
      event.clientX < rect.left ||
      event.clientX > rect.right ||
      event.clientY < rect.top ||
      event.clientY > rect.bottom
    )
      dialog.close()
  })
}

/* Image Zoom Viewer */
const viewer = $('#viewer')
const pan = viewer.querySelector('.pan')
const photo = pan.querySelector('img')
function zoom(on) {
  pan.classList.toggle('zoomed', on)
  pan.scrollLeft = (pan.scrollWidth - pan.clientWidth) / 2
  pan.scrollTop = 0
}
for (const trigger of all('[data-zoom]')) {
  trigger.addEventListener('click', () => {
    const original = trigger.querySelector('img')
    photo.src = original.src.replace('.webp', '@2x.webp')
    photo.alt = original.alt
    viewer.showModal()
    zoom(false)
  })
}
photo.addEventListener('click', () => zoom(!pan.classList.contains('zoomed')))
pan.addEventListener('click', (event) => {
  if (event.target === pan) viewer.close()
})

/* Active Nav Spy + Reading Progress */
const links = all('.section-links a')
const targets = links.map((link) => doc.querySelector(link.hash))
const progressBar = $('#scroll-progress')
let active
function updateScrollState() {
  const scrollable = doc.documentElement.scrollHeight - globalThis.innerHeight
  if (progressBar && scrollable > 0) {
    const ratio = Math.min(1, Math.max(0, globalThis.scrollY / scrollable))
    progressBar.style.transform = `scaleX(${ratio.toFixed(4)})`
  }
  const line = $('header').offsetHeight + Math.min(globalThis.innerHeight * 0.32, 240)
  const index = targets.reduce((n, section, i) => (section.getBoundingClientRect().top <= line ? i : n), 0)
  if (index === active) return
  active = index
  links.forEach((link, i) => {
    if (index === i) link.setAttribute('aria-current', 'location')
    else link.removeAttribute('aria-current')
  })
}
globalThis.addEventListener('scroll', updateScrollState, { passive: true })
globalThis.addEventListener('resize', updateScrollState)
updateScrollState()

/* Scroll Reveal */
if ('IntersectionObserver' in globalThis && !reducedMotion()) {
  doc.documentElement.classList.add('js')
  const reveals = all('.reveal')
  const observer = new IntersectionObserver(
    (entries) => {
      entries.forEach((entry) => {
        if (!entry.isIntersecting) return
        entry.target.classList.add('in')
        observer.unobserve(entry.target)
      })
    },
    { rootMargin: '0px 0px -6% 0px', threshold: 0.05 },
  )
  reveals.forEach((el) => observer.observe(el))
}
