// Use a disposable remote and inject local stand-ins for macOS packaging and gh.
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import {
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  rmSync,
  writeFileSync,
} from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test from 'node:test'
import { release } from './publish-release.ts'
import { releaseSource } from './release.ts'

const git = (...args: string[]) =>
  execFileSync(
    'git',
    [
      '-c',
      'user.name=Test',
      '-c',
      'user.email=test@example.invalid',
      '-c',
      'commit.gpgsign=false',
      '-c',
      'tag.gpgsign=false',
      ...args,
    ],
    { encoding: 'utf8' },
  ).trim()

function fixture(t: import('node:test').TestContext) {
  const cwd = process.cwd()
  const sandbox = mkdtempSync(join(tmpdir(), 'paper-isle-publish-'))
  t.after(() => {
    process.chdir(cwd)
    rmSync(sandbox, { recursive: true, force: true })
  })
  process.chdir(sandbox)
  git('init', '-q', '--bare', 'remote.git')
  git('init', '-q', '-b', 'main', 'source')
  process.chdir('source')
  git('remote', 'add', 'origin', '../remote.git')
  mkdirSync('src-nsh')
  for (const path of ['package.json', 'package-lock.json', 'src-nsh/Cargo.toml', 'src-nsh/Cargo.lock']) {
    cpSync(join(cwd, path), path)
  }
  mkdirSync('docs/releases', { recursive: true })
  writeFileSync('docs/releases/v0.10.0.md', '# 纸屿 v0.10.0 · 测试版本\n\n发布说明\n')
  git('add', '.')
  git('commit', '-qm', 'initial')
  git('tag', 'v0.9.9')
  git('tag', 'v0.10.0-beta')
  git('push', '-q', '--tags', 'origin', 'main')
  return git('rev-parse', 'HEAD')
}

test('only explicit, newer stable versions can be prepared', (t) => {
  fixture(t)
  for (const tag of ['0.1.0', 'v1.2.3-rc', 'v01.2.3', 'refs/tags/v1.0.0', 'v0.9.9', 'v0.8.10']) {
    assert.throws(() => releaseSource(tag))
  }
  assert.throws(() => release([]), /用法/)
  assert.throws(() => release(['v0.10.0', '--publish']), /Unknown option/)
  git('commit', '--allow-empty', '-qm', 'unpublished')
  git('tag', 'v0.10.0')
  assert.throws(() => releaseSource('v0.10.1'), /merge-base/)
})

test('local build uses remote main, leaves working files alone and only uploads on --draft', (t) => {
  const sha = fixture(t)
  git('switch', '-qc', 'topic')
  writeFileSync('other.txt', 'local only')
  git('add', 'other.txt')
  git('commit', '-qm', 'local')
  writeFileSync('package.json', 'uncommitted')
  const build = (source: string, zip: string) => {
    assert.equal(existsSync(join(source, 'other.txt')), false)
    assert.equal(JSON.parse(readFileSync(join(source, 'package.json'), 'utf8')).version, '0.10.0')
    writeFileSync(zip, 'test zip')
  }
  const calls: string[][] = []
  const upload = (args: string[]) => {
    calls.push(args)
  }
  release(['v0.10.0'], build, upload)
  assert.equal(calls.length, 0)
  assert.equal(readFileSync('package.json', 'utf8'), 'uncommitted')
  const name = 'Paper-Isle-v0.10.0-macOS-arm64.zip'
  const path = join('release', 'v0.10.0', name)
  execFileSync('shasum', ['-a', '256', '-c', name + '.sha256'], { cwd: 'release/v0.10.0' })
  release(['v0.10.0', '--draft'], build, upload)
  assert.deepEqual(calls, [
    [
      'release',
      'create',
      'v0.10.0',
      '--draft',
      '--target',
      sha,
      '--title',
      '纸屿 v0.10.0 · 测试版本',
      '--notes',
      '发布说明\n',
      path,
      path + '.sha256',
    ],
  ])
  assert.equal(git('tag', '--list', 'v0.10.0'), '')
  assert.deepEqual(readdirSync('release'), ['v0.10.0'])
})

test('an interrupted build or a changed main never creates a draft', (t) => {
  fixture(t)
  const upload = () => assert.fail('unexpected upload')
  const args = ['v0.10.1', '--draft']
  assert.throws(
    () =>
      release(
        args,
        () => {
          throw Error('interrupted')
        },
        upload,
      ),
    /interrupted/,
  )
  assert.deepEqual(readdirSync('release'), [])
  assert.throws(
    () =>
      release(
        args,
        (_source, zip) => {
          writeFileSync(zip, 'test zip')
          git('commit', '--allow-empty', '-qm', 'next')
          git('push', '-q', 'origin', 'main')
        },
        upload,
      ),
    /main 有更新/,
  )
})
