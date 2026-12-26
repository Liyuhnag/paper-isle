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
