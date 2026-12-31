import { execFileSync } from 'node:child_process'
import { copyFile, mkdir, mkdtemp, readFile, rename, rm, writeFile } from 'node:fs/promises'
import { join } from 'node:path'
import { parseArgs } from 'node:util'

if (process.platform !== 'darwin') throw Error('请在 macOS 打包')
const { values } = parseArgs({ options: { target: { type: 'string' }, 'app-only': { type: 'boolean' } } })
const target = values.target
if (target && target !== 'aarch64-apple-darwin') throw Error('不支持的 macOS 打包目标')
const arch = target ? 'arm64' : process.arch
const run = (command: string, ...args: string[]) =>
  execFileSync(command, args, {
    stdio: 'inherit',
    env: { ...process.env, MACOSX_DEPLOYMENT_TARGET: '14.0' },
  })
const { version } = JSON.parse(await readFile('package.json', 'utf8'))
if (!/^\d+\.\d+\.\d+$/.test(version)) throw Error('应用版本无效')
// Rebuild without the smoke feature, even if a test was the last Cargo invocation.
run(
  'cargo',
  'build',
  '--manifest-path',
  'src-nsh/Cargo.toml',
  '--release',
  '--locked',
  ...(target ? ['--target', target] : []),
)
const app = '纸屿.app'
const archive = '纸屿-macOS-' + arch + '.zip'
await mkdir('release', { recursive: true })
const stage = await mkdtemp('release/.stage-')
const bundle = join(stage, app)
const contents = join(bundle, 'Contents')
const binary = join(contents, 'MacOS/paper-isle')
try {
  await mkdir(join(contents, 'MacOS'), { recursive: true })
  await mkdir(join(contents, 'Resources'))
  await copyFile(
    join(process.env.CARGO_TARGET_DIR || 'src-nsh/target', target || '', 'release/paper-isle'),
    binary,
  )
  await copyFile('src-nsh/icons/icon.icns', join(contents, 'Resources/icon.icns'))
  await copyFile('src-nsh/fonts/OFL.txt', join(contents, 'Resources/OFL.txt'))
  await copyFile('src-nsh/Lucide-LICENSE.txt', join(contents, 'Resources/Lucide-LICENSE.txt'))
  await copyFile('src-nsh/Pinyin-LICENSE.txt', join(contents, 'Resources/Pinyin-LICENSE.txt'))
  await copyFile('src-nsh/Books-LICENSES.txt', join(contents, 'Resources/Books-LICENSES.txt'))
  const plist = (await readFile('src-nsh/mac/Info.plist', 'utf8')).replaceAll('@VERSION@', version)
  await writeFile(join(contents, 'Info.plist'), plist)
  run('plutil', '-lint', join(contents, 'Info.plist'))
  run('lipo', binary, '-verify_arch', arch === 'x64' ? 'x86_64' : arch)
  const linked = execFileSync('otool', ['-L', binary], { encoding: 'utf8' })
  if (/(WebKit|JavaScriptCore)\.framework/.test(linked)) throw Error('原生版不应链接网页运行时')
  run('codesign', '--force', '--sign', '-', bundle)
  run('codesign', '--verify', '--deep', '--strict', bundle)
  if (!values['app-only']) {
    run('ditto', '-c', '-k', '--keepParent', bundle, join(stage, archive))
    await rename(join(stage, archive), join('release', archive))
    console.log('已生成 release/' + archive)
  }
  await rm(join('release', app), { recursive: true, force: true })
  await rename(bundle, join('release', app))
  console.log('已生成 release/' + app)
} finally {
  await rm(stage, { recursive: true, force: true })
}
