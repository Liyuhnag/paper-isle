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

/* Light / Dark Dual Theme with Circular View Transition Ripple */
const themeBtn = $('#theme-toggle')
const themeMeta = $('#theme-meta')
let manualPaperTheme = false
function syncDefaultPaperTheme(dark) {
  if (manualPaperTheme) return
  const card = $('#slash-playground')
  if (!card) return
  const target = dark ? 'ink' : 'wisteria'
  card.dataset.paperTheme = target
  all('.swatch-btn').forEach((s) => s.setAttribute('aria-pressed', String(s.dataset.paper === target)))
}

function applyTheme(theme, persist) {
  const dark = theme === 'dark'
  doc.documentElement.dataset.theme = dark ? 'dark' : 'light'
  syncDefaultPaperTheme(dark)
  if (themeMeta) themeMeta.content = dark ? '#141416' : '#f5f5f7'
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

/* Hero 3D Cursor Tilt & Ambient Aura */
const macTilt = $('#mac-tilt')
const heroSection = $('#overview')
const heroAura = $('#hero-aura')
if (macTilt && globalThis.matchMedia('(pointer: fine)').matches) {
  macTilt.addEventListener('pointermove', (event) => {
    if (reducedMotion()) return
    const rect = macTilt.getBoundingClientRect()
    const px = (event.clientX - rect.left) / rect.width
    const py = (event.clientY - rect.top) / rect.height
    const rx = (0.5 - py) * 7
    const ry = (px - 0.5) * 9
    macTilt.style.transform = `rotateX(${rx.toFixed(2)}deg) rotateY(${ry.toFixed(2)}deg) translateY(-2px)`
    macTilt.style.setProperty('--gx', `${(px * 100).toFixed(1)}%`)
    macTilt.style.setProperty('--gy', `${(py * 100).toFixed(1)}%`)
  })
  macTilt.addEventListener('pointerleave', () => {
    macTilt.style.transform = ''
  })
}
if (heroSection && heroAura && globalThis.matchMedia('(pointer: fine)').matches) {
  heroSection.addEventListener('pointermove', (event) => {
    if (reducedMotion()) return
    const rect = heroSection.getBoundingClientRect()
    const dx = ((event.clientX - rect.left) / rect.width - 0.5) * 44
    const dy = ((event.clientY - rect.top) / rect.height - 0.5) * 26
    heroAura.style.transform = `translate(calc(-50% + ${dx.toFixed(1)}px), calc(-50% + ${dy.toFixed(1)}px))`
  })
}

/* Cursor-Tracking Spotlight on Cards */
if (globalThis.matchMedia('(pointer: fine)').matches) {
  for (const card of all('.spotlight')) {
    card.addEventListener('pointermove', (event) => {
      const rect = card.getBoundingClientRect()
      card.style.setProperty('--mx', `${(event.clientX - rect.left).toFixed(1)}px`)
      card.style.setProperty('--my', `${(event.clientY - rect.top).toFixed(1)}px`)
    })
  }
}

/* Feature Tabs + Spring-Sliding Pill Glider */
const modesBar = $('.modes')
const glider = $('#tab-glider')
const tabs = all('#features [role=tab]')
function syncGlider(activeTab) {
  if (!glider || !activeTab) return
  glider.style.width = `${activeTab.offsetWidth}px`
  glider.style.transform = `translateX(${activeTab.offsetLeft}px)`
  modesBar.classList.add('ready')
}
function chooseTab(tab) {
  tabs.forEach((button) => {
    const current = button === tab
    button.setAttribute('aria-selected', String(current))
    button.tabIndex = current ? 0 : -1
    doc.getElementById(button.getAttribute('aria-controls')).hidden = !current
  })
  syncGlider(tab)
}
tabs.forEach((button, i) => {
  button.addEventListener('click', () => chooseTab(button))
  button.addEventListener('keydown', (event) => {
    const nextIndex = {
      ArrowLeft: (i + tabs.length - 1) % tabs.length,
      ArrowRight: (i + 1) % tabs.length,
      Home: 0,
      End: tabs.length - 1,
    }[event.key]
    if (nextIndex === undefined) return
    event.preventDefault()
    chooseTab(tabs[nextIndex])
    tabs[nextIndex].focus()
  })
})
syncGlider(tabs.find((t) => t.getAttribute('aria-selected') === 'true'))
globalThis.addEventListener('resize', () => {
  syncGlider(tabs.find((t) => t.getAttribute('aria-selected') === 'true'))
})

/* Tile A: Interactive Paper Isle Theme & / Slash Command Playground */
const playground = $('#slash-playground')
if (playground) {
  const swatches = all('.swatch-btn')
  const playTabs = all('.mini-tab')
  const slashSlot = $('#slash-slot')
  const slashFeedback = $('#slash-feedback')
  const slashChips = all('.slash-chip')

  swatches.forEach((btn) => {
    btn.addEventListener('click', () => {
      manualPaperTheme = true
      swatches.forEach((s) => s.setAttribute('aria-pressed', String(s === btn)))
      playground.dataset.paperTheme = btn.dataset.paper
      slashFeedback.textContent = `已切换「${btn.textContent.trim()}」主题`
    })
  })

  playTabs.forEach((tab) => {
    tab.addEventListener('click', () => {
      playTabs.forEach((t) => {
        const current = t === tab
        t.setAttribute('aria-selected', String(current))
        doc.getElementById(t.getAttribute('aria-controls')).hidden = !current
      })
    })
  })

  const blocks = {
    h2: ['已执行 /2 · 二级标题', '<h5>傍晚沿着河岸散步</h5>'],
    table: [
      '已执行 /bg · 可编辑表格',
      '<table class="mini-table"><thead><tr><th>地点</th><th>随笔要点</th></tr></thead><tbody><tr><td>鸭川河岸</td><td>雨后风很轻，白鹭在浅水里等鱼</td></tr><tr><td>旧书店</td><td>挑一张明信片夹进书页</td></tr></tbody></table>',
    ],
    code: [
      '已执行 /dmk · 语法高亮代码块',
      '<pre class="mini-code mono">$ shasum -a 256 -c Paper-Isle-v0.2.0.sha256\nPaper-Isle-v0.2.0-macOS-arm64.zip: OK</pre>',
    ],
    quote: [
      '已执行 /yy · 文学引用块',
      '<blockquote>「把周末交给山野，去听风穿过松林的声音。」</blockquote>',
    ],
  }

  slashChips.forEach((chip) => {
    chip.addEventListener('click', () => {
      const [label, html] = blocks[chip.dataset.cmd]
      slashChips.forEach((c) => c.classList.toggle('active', c === chip))
      slashFeedback.textContent = label
      slashSlot.innerHTML = html
    })
  })
}

/* Tile B: Live Streaming Agent Rewrite + Interactive Diff + Context JSON */
const diffDemo = $('#diff-demo')
if (diffDemo) {
  const status = $('#diff-status')
  const proposal = $('#diff-proposal')
  const suggestion = $('#diff-suggestion')
  const result = $('#diff-result')
  const controls = $('#diff-controls')
  const resetWrap = $('#diff-reset-wrap')
  const wbTabs = all('.wb-btn')
  const streamBtn = $('#diff-stream')

  const variants = [
    '看暮色落进松林，再等清晨的第一缕光照亮雪山。',
    '在湖岸守一场暮色，翌日迎着第一束晨光看雪山醒来。',
    '慢慢等日落沉进山谷，清晨推开门就能望见雪线泛金。',
  ]
  let variantIdx = 0
  let streamTimer

  wbTabs.forEach((tab) => {
    tab.addEventListener('click', () => {
      wbTabs.forEach((btn) => {
        const current = btn === tab
        btn.setAttribute('aria-selected', String(current))
        doc.getElementById(btn.getAttribute('aria-controls')).hidden = !current
      })
      if (tab.id === 'wb-tab-ctx') {
        status.textContent = '发送前可见'
      } else {
        setDiffState(diffDemo.dataset.state || 'pending')
      }
    })
  })

  function setDiffState(state) {
    globalThis.clearInterval(streamTimer)
    suggestion.parentElement.classList.remove('streaming')
    diffDemo.dataset.state = state
    const pending = state === 'pending'
    proposal.hidden = !pending
    result.hidden = pending
    controls.hidden = !pending
    resetWrap.hidden = pending
    if (pending) {
      status.textContent = '待审阅 · L7'
    } else if (state === 'accepted') {
      status.textContent = '已采纳 · 可撤销'
      result.textContent = variants[variantIdx]
    } else {
      status.textContent = '已退回 · 保留原句'
      result.textContent = '等一场日落，再看清晨的第一缕光落在雪山上。'
    }
  }

  streamBtn.addEventListener('click', () => {
    globalThis.clearInterval(streamTimer)
    variantIdx = (variantIdx + 1) % variants.length
    const full = variants[variantIdx]
    if (reducedMotion()) {
      suggestion.textContent = full
      status.textContent = 'Codex · 新建议就绪'
      return
    }
    let cursor = 0
    suggestion.textContent = ''
    suggestion.parentElement.classList.add('streaming')
    status.textContent = 'Codex 流式生成中…'
    streamTimer = globalThis.setInterval(() => {
      cursor += 2
      suggestion.textContent = full.slice(0, cursor)
      if (cursor >= full.length) {
        globalThis.clearInterval(streamTimer)
        suggestion.textContent = full
        suggestion.parentElement.classList.remove('streaming')
        status.textContent = 'Codex · 新建议就绪'
      }
    }, 28)
  })

  $('#diff-accept').addEventListener('click', () => setDiffState('accepted'))
  $('#diff-reject').addEventListener('click', () => setDiffState('rejected'))
  $('#diff-reset').addEventListener('click', () => setDiffState('pending'))
}

/* Tile C: Interactive Dual-Version Simulator */
const versionSim = $('#version-sim')
if (versionSim) {
  let draftNum = 3
  let shelfNum = 2
  const draftVer = $('#draft-ver')
  const shelfVer = $('#shelf-ver')
  const shelfDesc = $('#shelf-desc')
  const draftCard = $('#flow-draft-card')
  const shelfCard = $('#flow-shelf-card')
  const bridge = $('#flow-bridge')
  const publishBtn = $('#sim-publish')

  function renderVersions() {
    const behind = draftNum - shelfNum
    draftVer.textContent = `第 ${draftNum} 稿 · 编辑中`
    if (behind > 0) {
      shelfVer.textContent = `第 ${shelfNum} 稿 · 稳定试读`
      shelfVer.classList.remove('synced')
      shelfDesc.textContent = `当前落后原稿 ${behind} 稿，两端仍稳定阅读第 ${shelfNum} 稿。准备好后再点上方推送。`
      publishBtn.classList.remove('idle')
      publishBtn.textContent = `更新到书架（推送第 ${draftNum} 稿）↓`
    } else {
      shelfVer.textContent = `第 ${shelfNum} 稿 · 已同步`
      shelfVer.classList.add('synced')
      shelfDesc.textContent = `Mac 与 iPhone 书架已同步至第 ${shelfNum} 稿。继续按 ⌘ S 改稿不会打断阅读。`
      publishBtn.classList.add('idle')
      publishBtn.textContent = '书架已是最新稿 ✓'
    }
  }

  $('#sim-save').addEventListener('click', () => {
    draftNum += 1
    renderVersions()
    draftCard.classList.add('bump')
    globalThis.setTimeout(() => draftCard.classList.remove('bump'), 360)
    notify(`已保存 Mac 本地原稿（第 ${draftNum} 稿），书架保持第 ${shelfNum} 稿`)
  })

  publishBtn.addEventListener('click', () => {
    if (draftNum === shelfNum) {
      notify('书架已经是最新稿，试试先点 ⌘ S 保存新草稿')
      return
    }
    bridge.classList.remove('sending')
    void bridge.offsetWidth
    bridge.classList.add('sending')
    globalThis.setTimeout(() => {
      shelfNum = draftNum
      renderVersions()
      shelfCard.classList.add('bump')
      globalThis.setTimeout(() => shelfCard.classList.remove('bump'), 420)
      notify(`已将第 ${shelfNum} 稿推送至双端书架`)
    }, 240)
  })
  renderVersions()
}

/* Interactive iPhone Focus Indicator */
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

/* Copy Command Buttons */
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
for (const button of all('[data-copy]')) {
  button.addEventListener('click', async () => {
    await copyText(button.dataset.copy)
    const label = button.textContent
    button.textContent = '已复制'
    notify('已复制命令到剪贴板')
    globalThis.setTimeout(() => {
      button.textContent = label
    }, 1400)
  })
}

/* Command Palette & Search (⌘K) */
const finder = $('#finder')
const query = $('#query')
const results = $('#results')
let activeHit = 0

const paletteItems = [
  { text: '切换浅色 / 深色主题', action: 'theme', tags: 'theme dark light 主题 黑白 夜间 日间 切换', kind: '命令' },
  { text: '复制源码克隆命令 (git clone)', action: 'copy-clone', tags: 'git clone npm 源码 构建 命令 复制', kind: '命令' },
  { text: '下载 Mac 版与安装说明', url: '#install', tags: 'macOS Apple 芯片 安装包 校验 签名', kind: '文档' },
  { text: '从源码构建与 SHA-256 校验', url: '#quickstart', tags: 'git clone npm rust tauri 编译 校验 开发版', kind: '开源' },
  { text: '在线体验纸屿', url: 'demo/', tags: '试用 演示 网页 Markdown', kind: '演示' },
  { text: 'Markdown 写作', url: '#features', tags: '排版 编辑 源码 拼音 斜杠 主题', feature: 'write', kind: '亮点' },
  { text: 'AI 协作', url: '#features', tags: 'Codex Claude Code Agent 改稿 润色 stdio', feature: 'agent', kind: '亮点' },
  { text: '沉浸阅读（开发版）', url: '#features', tags: '划线 想法 阅读笔记 PDF TXT', feature: 'read', kind: '亮点' },
  { text: '互动实验室：主题、/ 命令与版本模拟', url: '#workflow', tags: '原稿 书架 审阅 采纳 紫藤 墨色 上下文 JSON', kind: '互动' },
  { text: 'iPhone 与跨设备读写计划', url: '#iphone', tags: 'EPUB 书架 读书 同步 手机 离线 Cloudflare', kind: '规划' },
  { text: '公开开源路线图', url: '#milestones', tags: '进度 规划 发布 开发版 隐私', kind: '开源' },
  { text: '文件保存与隐私', url: '#files', tags: 'Markdown 本地 文件夹 账号', kind: '问答' },
  { text: '接入本机 Agent', url: '#agent', tags: 'AI 账户 权限 Codex Claude', kind: '问答' },
  { text: '在线体验与数据', url: '#demo', tags: '浏览器 安全 上传 保存', kind: '问答' },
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
    : paletteItems.slice(0, 8)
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
        if (item.feature) el.dataset.feature = item.feature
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

/* Global ⌘K / Ctrl+K shortcut */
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
  if (link.dataset.feature) chooseTab(doc.getElementById('tab-' + link.dataset.feature))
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

/* Active Sub-Nav Location Spy + Reading Progress Bar */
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

/* Subtle Scroll Reveal */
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
