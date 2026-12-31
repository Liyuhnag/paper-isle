;(async () => {
  window.addEventListener('error', (e) => (window.testError = e.message))
  window.addEventListener('unhandledrejection', (e) => (window.testError = String(e.reason)))
  const $ = (selector) => document.querySelector(selector)
  const wait = async (description, condition) => {
    window.smokeResult = description
    for (let i = 0; i < 100; i++) {
      if (condition()) return
      await new Promise((resolve) => setTimeout(resolve, 40))
    }
    throw Error(description + ' ' + document.body.innerText.slice(0, 260))
  }
  const key = (key) =>
    window.dispatchEvent(new KeyboardEvent('keydown', { key, metaKey: true, cancelable: true }))
  await wait('recent projects', () => $('.recent-projects button'))
  $('.recent-projects button').click()
  await wait('open project', () => $('.cm-content') && $('.file.active')?.textContent.trim() === 'README.md')
  await wait('native local image', () => $('.picture-zoom img')?.naturalWidth > 0)
  key(',')
  await wait('native iPhone settings', () => $('.phone-settings .phone-primary'))
  if ($('.phone-settings [role="status"]')) throw Error('iPhone connection should start off')
  key('Escape')
  await wait('return from iPhone settings', () => !$('.phone-settings'))
  await wait('external-create', () => $('.folder[title="外部目录"]'))
  $('.folder[title="外部目录"]').click()
  await wait('show new document', () => $('.file[title="桌面端测试/外部目录/新增.md"]'))
  const originalId = $('.file[title="桌面端测试/外部目录/新增.md"]').dataset.noteId
  await wait(
    'external-rename',
    () => $('.file[title="桌面端测试/归档/新增.md"]')?.dataset.noteId === originalId,
  )
  await wait('external-remove', () => !$('.folder[title="归档"]'))
  $('.refresh-project').click()
  await wait('manual refresh', () => $('.notice')?.textContent.includes('已重新读取'))
  if ($('.file.active')?.textContent.trim() !== 'README.md') throw Error('refresh changed active file')
  const photo = $('.picture-zoom img')
  const rect = photo.getBoundingClientRect()
  photo.dispatchEvent(
    new MouseEvent('contextmenu', {
      button: 2,
      bubbles: true,
      cancelable: true,
      clientX: rect.left + 2,
      clientY: rect.top + 2,
    }),
  )
  await wait('native image menu', () => $('.editor-popup [aria-label="在 Finder 中显示"]:enabled'))
  $('.editor-popup').dispatchEvent(
    new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }),
  )
  await wait('close image menu', () => !$('.editor-popup'))
  $('.cm-content').dispatchEvent(
    new KeyboardEvent('keydown', { key: 'F10', shiftKey: true, bubbles: true, cancelable: true }),
  )
  await wait('keyboard chapter menu', () => $('.editor-popup [aria-label="复制整个章节"]'))
  $('.editor-popup').dispatchEvent(
    new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }),
  )
  await wait('close chapter menu', () => !$('.editor-popup'))
  $('.summon').click()
  await wait('open Agent', () => $('.model'))
  const adjust = (control, key) =>
    control.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true }))
  const tree = $('[aria-controls="library-pane"]')
  const agent = $('[aria-controls="agent-pane"]')
  adjust(tree, 'Enter')
  adjust(agent, 'Enter')
  await wait('default widths', () =>
    ['library', 'agent'].every(
      (side) => !JSON.parse(localStorage.getItem('paper-isle.panes.v1') || '{}')[side],
    ),
  )
  const before = $('.writing').offsetWidth
  adjust(tree, 'ArrowRight')
  adjust(agent, 'ArrowLeft')
  await wait('resize both docked panels', () => $('.writing').offsetWidth === before - 24)
  adjust(tree, 'Enter')
  adjust(agent, 'Enter')
  await wait('reset panel widths', () => $('.writing').offsetWidth === before)
  $('.model').click()
  // Do not send anything unless the isolated example executable is selected.
  const fixture = '.model-list button[title$="/paper-isle-smoke-cli"]'
  await wait('detect test Agent', () => $(fixture))
  $(fixture).click()
  await wait('select test Agent', () => $('.model').textContent === 'Claude Code')
  const ask = async () => {
    const field = $('.composer textarea')
    Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value').set.call(field, '测试')
    field.dispatchEvent(new Event('input', { bubbles: true }))
    await wait('enable test Agent', () => $('.send[aria-label="发送给 Claude Code"]:enabled'))
    $('.send').click()
  }
  await ask()
  await wait(
    'render CLI Markdown',
    () =>
      $('.agent-markdown p strong')?.textContent === '首段已完成。' &&
      $('.agent-markdown ol li strong')?.textContent === '中文要点' &&
      $('.agent-markdown blockquote')?.textContent === '引用文字',
  )
  await ask()
  await wait('resume CLI session', () => $('.messages').innerText.includes('继续回复中'))
  $('.send[aria-label="停止回复"]').click()
  await wait('interrupt CLI', () => $('.messages').innerText.includes('已停止'))
  if ($('.unsaved-dot')) throw Error('Agent modified the document')
  const choose = async (selector, label) => {
    const match = () =>
      [...document.querySelectorAll(selector)].find((item) => item.textContent.includes(label))
    await wait(label, match)
    match().click()
  }
  $('[title="选择模型"]').click()
  await choose('.agent-options-list button', 'Test Sonnet')
  await wait('model selected', () => $('[title="选择模型"]').textContent.includes('Test Sonnet'))
  $('[title="思考强度"]').click()
  await choose('.agent-options-list button', 'high')
  await wait('effort selected', () => $('[title="思考强度"]').textContent.includes('高'))
  $('[title="权限模式"]').click()
  await choose('.permission-menu button', '监督')
  await wait('supervised mode', () => $('[data-permission="supervised"]'))
  await ask()
  await choose('.agent-approval button', '允许一次')
  await wait(
    'refresh edits after CLI writes',
    () =>
      $('.cm-content').textContent.includes('助手写入') &&
      $('.file[title="桌面端测试/助手新建.md"]') &&
      $('.agent-changes'),
  )
  if ($('.unsaved-dot')) throw Error('Agent disk change became an unsaved draft')
  $('[title="收起 Agent"]').click()
  const editor = $('.cm-content')
  if (getComputedStyle($('.cm-editor')).display !== 'flex')
    throw Error(
      'CodeMirror stylesheet blocked ' +
        JSON.stringify([...document.querySelectorAll('style')].map((el) => [el.nonce?.length, !!el.sheet])),
    )
  if (getComputedStyle($('.workspace')).display === 'block') throw Error('App stylesheet blocked')
  const original = await fetch($('.picture-zoom img').src)
  if (!original.ok || (await original.blob()).size < 200) throw Error('Native image export not readable')
  editor.focus()
  const range = document.createRange()
  range.selectNodeContents(editor)
  range.collapse(false)
  const selection = getSelection()
  selection.removeAllRanges()
  selection.addRange(range)
  document.execCommand('insertText', false, '写入成功')
  await wait('edit text', () => $('.path .unsaved-dot'))
  key('s')
  await wait('save text', () => !$('.path .unsaved-dot'))
  window.dispatchEvent(new CustomEvent('paper-menu', { detail: 'new' }))
  await wait('new note dialog', () => $('#entry-name'))
  const input = $('#entry-name')
  Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(input, '新笔记')
  input.dispatchEvent(new Event('input', { bubbles: true }))
  await wait('new note input', () => !$('.dialog button[type=submit]').disabled)
  $('.dialog button[type=submit]').click()
  await wait('create new file', () => $('.file.active')?.textContent.trim() === '新笔记.md')
  const transfer = new DataTransfer()
  const bytes = Uint8Array.from(
    atob('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVQIHWP4z8DwHwAFAAH/VscvDQAAAABJRU5ErkJggg=='),
    (c) => c.charCodeAt(0),
  )
  transfer.items.add(new File([bytes], 'image.png', { type: 'image/png' }))
  const event = new Event('paste', { bubbles: true, cancelable: true })
  Object.defineProperty(event, 'clipboardData', { value: transfer })
  $('.cm-content').dispatchEvent(event)
  await wait('paste image', () => $('.path .unsaved-dot') && $('.project-image'))
  key('s')
  await wait('save new note', () => !$('.path .unsaved-dot'))
  $('[title="桌面端测试/config.yaml"]').click()
  await wait('YAML', () => $('.format-tag.type-yaml'))
  $('[title="桌面端测试/doc.xml"]').click()
  await wait('XML', () => $('.format-tag.type-xml'))
  $('.project-row .row-more').click()
  await wait('project menu', () => $('.tree-menu'))
  const close = [...document.querySelectorAll('.tree-menu button')].find((item) =>
    item.textContent.includes('关闭项目'),
  )
  close.click()
  await wait('close project', () => $('.recent-projects button') && !$('.cm-content'))
  $('.recent-projects button').click()
  await wait('reopen from disk', () => $('.cm-content')?.textContent.includes('写入成功'))
  $('[title="桌面端测试/新笔记.md"]').click()
  await wait(
    'pasted image after reopening',
    () => $('.file.active')?.textContent.trim() === '新笔记.md' && $('.picture-zoom img')?.naturalWidth === 1,
  )
  window.smokeResult = 'SMOKE_OK'
})().catch((error) => {
  window.smokeResult = 'ERROR: ' + error.message
})
