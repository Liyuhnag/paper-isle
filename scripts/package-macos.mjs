import { execFileSync } from 'node:child_process'
import { mkdir, mkdtemp, rename, rm } from 'node:fs/promises'
import { join } from 'node:path'

if (process.platform !== 'darwin') throw Error('请在 macOS 打包')
const target = process.argv[2] || ''
if (target && target !== 'aarch64-apple-darwin') throw Error('不支持的 macOS 打包目标')
const arch = target ? 'arm64' : process.arch
await mkdir('release', { recursive: true })
const stage = await mkdtemp('release/.stage-')
const app = '纸屿.app'
const archive = '纸屿-macOS-' + arch + '.zip'
const run = (command, ...args) => execFileSync(command, args, { stdio: 'inherit' })
try {
  run('ditto', join('src-tauri/target', target, 'release/bundle/macos', app), join(stage, app))
  run('lipo', join(stage, app, 'Contents/MacOS/paper-isle'), '-verify_arch', arch === 'x64' ? 'x86_64' : arch)
  run('codesign', '--verify', '--deep', '--strict', join(stage, app))
  run('ditto', '-c', '-k', '--keepParent', join(stage, app), join(stage, archive))
  await rm(join('release', app), { recursive: true, force: true })
  await rename(join(stage, app), join('release', app))
  await rename(join(stage, archive), join('release', archive))
  console.log('已生成 release/' + app + ' 和 release/' + archive)
} finally {
  await rm(stage, { recursive: true, force: true })
}
