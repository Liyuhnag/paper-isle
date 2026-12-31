#!/usr/bin/env node
// Offline CLI peer embedded only in the native smoke build.
import { appendFileSync, writeFileSync } from 'node:fs'
import { basename } from 'node:path'
import { createInterface } from 'node:readline'
import { setTimeout as delay } from 'node:timers/promises'

const args = process.argv.slice(2).join(' ')
const session = '2147ef85-8191-4a87-86fe-dcf611f0c4c1'
const send = (message: object) => console.log(JSON.stringify(message))
const delta = (text: string) => send({ type: 'stream_event', event: { delta: { type: 'text_delta', text } } })
const result = (session_id: string, text: string) =>
  send({ type: 'result', subtype: 'success', is_error: false, session_id, result: text })

async function edit() {
  const input = createInterface({ input: process.stdin })
  const lines = input[Symbol.asyncIterator]()
  const read = async (): Promise<string> => {
    const line = await lines.next()
    if (line.done) throw Error('Missing test input')
    return line.value
  }
  try {
    await read()
    send({
      type: 'control_response',
      response: {
        request_id: 'paper-isle-init',
        subtype: 'success',
        response: {
          current_permission_mode: 'default',
          models: [{ value: 'test-sonnet', displayName: 'Test Sonnet', supportedEffortLevels: ['high'] }],
        },
      },
    })
    if (args.includes('--permission-mode dontAsk')) return
    if (!/--permission-mode manual.*--model test-sonnet.*--effort high/.test(args))
      throw Error('Invalid options')
    if (!(await read()).includes('README.md') || basename(process.cwd()) !== '桌面端测试')
      throw Error('Expected smoke workspace')
    send({
      type: 'control_request',
      request_id: 'check-write',
      request: {
        subtype: 'can_use_tool',
        tool_name: 'Edit',
        input: { file_path: 'README.md', new_string: '助手写入' },
      },
    })
    if (!(await read()).includes('"behavior":"allow"')) throw Error('Missing approval')
    appendFileSync('README.md', '助手写入')
    writeFileSync('助手新建.md', '# 助手新建\n')
    result('2147ef85-8191-4a87-86fe-dcf611f0c4c2', '已写入磁盘')
  } finally {
    input.close()
    process.stdin.destroy()
  }
}

if (args.includes('--input-format stream-json')) {
  await edit()
} else {
  let prompt = ''
  for await (const part of process.stdin.setEncoding('utf8')) prompt += part
  if (!prompt.includes('桌面测试')) throw Error('Expected smoke prompt')
  if (args.includes('--resume ' + session)) {
    delta('继续回复中')
    await delay(10000)
  } else {
    delta('首段')
    await delay(250)
    result(session, '**首段已完成。**继续\n\n1. **中文要点**\n\n> 引用文字')
  }
}
