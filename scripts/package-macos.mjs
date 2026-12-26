import { execFileSync } from 'node:child_process'
import { mkdir, mkdtemp, rename, rm } from 'node:fs/promises'
import { join } from 'node:path'

if (process.platform !== 'darwin') throw Error('请在 macOS 打包')
await mkdir('release', { recursive: true })
const stage = await mkdtemp('release/.stage-')
const app = '纸屿.app'
const archive = '纸屿-macOS-' + process.arch + '.zip'
const run = (command, ...args) => execFileSync(command, args, { stdio: 'inherit' })
try {
  run('ditto', join('src-tauri/target/release/bundle/macos', app), join(stage, app))
  run('codesign', '--verify', '--deep', '--strict', join(stage, app))
  run('ditto', '-c', '-k', '--keepParent', join(stage, app), join(stage, archive))
  await rm(join('release', app), { recursive: true, force: true })
  await rename(join(stage, app), join('release', app))
  await rename(join(stage, archive), join('release', archive))
  console.log('已生成 release/' + app + ' 和 release/' + archive)
} finally {
  await rm(stage, { recursive: true, force: true })
}
