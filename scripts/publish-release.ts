import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { existsSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { parseArgs } from 'node:util'
import { releaseSource, stamp } from './release.ts'

function build(source: string, zip: string, tag: string) {
  execFileSync(process.execPath, ['scripts/package-macos.ts'], {
    cwd: source,
    env: { ...process.env, CARGO_TARGET_DIR: resolve('.cache/release-target') },
    stdio: 'inherit',
  })
  renameSync(join(source, 'release/纸屿-macOS-arm64.zip'), zip)
  execFileSync('unzip', ['-tq', zip])
  const extracted = join(source, 'extracted')
  execFileSync('ditto', ['-x', '-k', zip, extracted])
  const app = join(extracted, '纸屿.app')
  execFileSync('codesign', ['--verify', '--deep', '--strict', app])
  const binary = join(app, 'Contents/MacOS/paper-isle')
  if (execFileSync('lipo', ['-archs', binary], { encoding: 'utf8' }).trim() !== 'arm64')
    throw Error('安装包不是 ARM64')
  const plist = join(app, 'Contents/Info.plist')
  for (const [key, expected] of Object.entries({
    LSMinimumSystemVersion: '14.0',
    CFBundleIdentifier: 'app.paperisle.editor',
    CFBundleShortVersionString: tag.slice(1),
  })) {
    const value = execFileSync('plutil', ['-extract', key, 'raw', plist], { encoding: 'utf8' }).trim()
    if (value !== expected) throw Error('安装包信息不匹配 ' + key)
  }
}

function notes(source: string, tag: string) {
  const path = join(source, 'docs/releases', tag + '.md')
  if (!existsSync(path))
    return [
      '--title',
      '纸屿 ' + tag,
      '--generate-notes',
      '--notes',
      '适用于 Apple Silicon Mac，要求 macOS 14 或更高版本。当前使用临时签名，尚未进行 Apple 公证。',
    ]
  const [title, blank, ...body] = readFileSync(path, 'utf8').split(/\r?\n/)
  if (!title.startsWith('# 纸屿 ' + tag + ' ') || blank !== '' || !body.join('').trim())
    throw Error('请检查发布说明的标题和正文 ' + path)
  return ['--title', title.slice(2), '--notes', body.join('\n')]
}

export function release(
  args: string[],
  packageApp = build,
  upload = (args: string[]) => {
    execFileSync('gh', args, { stdio: 'inherit' })
  },
) {
  const { values, positionals } = parseArgs({
    args,
    options: { draft: { type: 'boolean' } },
    allowPositionals: true,
  })
  if (positionals.length !== 1) throw Error('用法：npm run release -- vX.Y.Z [--draft]')
  const [tag] = positionals
  const sha = releaseSource(tag)
  console.log('准备发布', tag, 'origin/main', sha)
  const output = join('release', tag)
  mkdirSync('release', { recursive: true })
  const temp = mkdtempSync('release/.build-')
  try {
    const source = join(temp, 'source')
    mkdirSync(source)
    const archive = join(temp, 'source.tar')
    execFileSync('git', ['archive', '--format=tar', '--output', archive, sha])
    execFileSync('tar', ['-xf', archive, '-C', source])
    stamp(tag, source)
    const name = 'Paper-Isle-' + tag + '-macOS-arm64.zip'
    const zip = join(temp, name)
    packageApp(source, zip, tag)
    const checksum = createHash('sha256').update(readFileSync(zip)).digest('hex')
    writeFileSync(zip + '.sha256', checksum + '  ' + name + '\n')
    mkdirSync(output, { recursive: true })
    const asset = join(output, name)
    renameSync(zip, asset)
    renameSync(zip + '.sha256', asset + '.sha256')
    console.log('本地文件', asset, asset + '.sha256')
    if (values.draft) {
      const description = notes(source, tag)
      if (releaseSource(tag) !== sha) throw Error('构建期间 main 有更新，请重新打包')
      upload(['release', 'create', tag, '--draft', '--target', sha, ...description, asset, asset + '.sha256'])
    }
  } finally {
    rmSync(temp, { recursive: true, force: true })
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  if (process.platform !== 'darwin' || process.arch !== 'arm64') throw Error('请在 Apple Silicon Mac 上运行')
  release(process.argv.slice(2))
}
