const doc = globalThis.document
const $ = (selector) => doc.querySelector(selector)
const all = (selector) => Array.from(doc.querySelectorAll(selector))
const menu = $('#open-menu')
const tabs = all('[role=tab]')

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

function chooseTab(tab) {
  tabs.forEach((button) => {
    const current = button === tab
    button.setAttribute('aria-selected', String(current))
    button.tabIndex = current ? 0 : -1
    doc.getElementById(button.getAttribute('aria-controls')).hidden = !current
  })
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

const finder = $('#finder')
const query = $('#query')
const results = $('#results')
const sections = [
  ['下载 Mac 版与安装说明', '#install', 'macOS Apple 芯片 安装包 校验 签名'],
  ['在线体验纸屿', 'demo/', '试用 演示 网页 Markdown'],
  ['Markdown 写作', '#features', '排版 编辑 源码', 'write'],
  ['AI 协作', '#features', 'Codex Claude Code Agent 改稿 润色', 'agent'],
  ['沉浸阅读（开发版）', '#features', '划线 想法 阅读笔记 PDF TXT', 'read'],
  ['iPhone 与跨设备读写计划', '#iphone', 'EPUB 书架 读书 同步 手机 离线'],
  ['文件保存与隐私', '#files', 'Markdown 本地 文件夹 账号'],
  ['接入本机 Agent', '#agent', 'AI 账户 权限 Codex Claude'],
  ['在线体验与数据', '#demo', '浏览器 安全 上传 保存'],
  ['使用指南', $('#guide-link').href, '教程 文档 帮助'],
  ['版本记录', $('#releases-link').href, '版本 更新 日志'],
  ['GitHub 仓库', $('.utilities a').href, '代码 源码'],
  ['反馈问题', $('#issue-link').href, '建议 帮助 支持'],
]
function search() {
  const words = query.value.toLowerCase().trim().split(/\s+/)
  const matches = words[0]
    ? sections.filter(([text, , tags]) =>
        words.every((word) => (text + ' ' + tags).toLowerCase().includes(word)),
      )
    : sections.slice(0, 6)
  $('#count').textContent = words[0]
    ? matches.length
      ? matches.length + ' 条结果'
      : '没有找到相关内容，请试试「阅读」或「安装」。'
    : '快速访问'
  results.replaceChildren(
    ...matches.map(([text, url, , feature]) => {
      const a = doc.createElement('a')
      a.textContent = text
      a.href = url
      if (feature) a.dataset.feature = feature
      return a
    }),
  )
}
query.addEventListener('input', search)
query.addEventListener('keydown', (event) => {
  if (event.isComposing) return
  if (event.key === 'Enter') results.firstElementChild?.click()
  if (event.key === 'ArrowDown') {
    event.preventDefault()
    results.firstElementChild?.focus()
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
    if (dialog === finder) {
      query.value = ''
      search()
    }
    dialog.showModal()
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

const links = all('.section-links a')
const targets = links.map((link) => doc.querySelector(link.hash))
let active
function updateLocation() {
  const line = $('header').offsetHeight + Math.min(globalThis.innerHeight * 0.32, 240)
  const index = targets.reduce((n, section, i) => (section.getBoundingClientRect().top <= line ? i : n), 0)
  if (index === active) return
  active = index
  links.forEach((link, i) => {
    if (index === i) link.setAttribute('aria-current', 'location')
    else link.removeAttribute('aria-current')
  })
}
globalThis.addEventListener('scroll', updateLocation, { passive: true })
globalThis.addEventListener('resize', updateLocation)
updateLocation()
