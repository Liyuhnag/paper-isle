import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test from 'node:test'
import { nextTag, plan, stamp } from './release.mjs'

test('semantic increments reset lower components and reject unsafe tags', () => {
  assert.equal(nextTag('v0.1.0', 'patch'), 'v0.1.1')
  assert.equal(nextTag('v0.9.19', 'minor'), 'v0.10.0')
  assert.equal(nextTag('v0.9.19', 'major'), 'v1.0.0')
  for (const tag of ['0.1.0', 'v1.2.3-rc', 'v01.2.3', 'refs/tags/v1.0.0']) {
    assert.throws(() => nextTag(tag, 'patch'))
  }
  assert.throws(() => nextTag('v1.0.0', 'invalid'))
})

function fixture(t) {
  const root = process.cwd()
  const dir = mkdtempSync(join(tmpdir(), 'paper-isle-version-'))
  t.after(() => {
    process.chdir(root)
    rmSync(dir, { recursive: true, force: true })
  })
  mkdirSync(join(dir, 'src-tauri'))
  for (const file of [
    'package.json',
    'package-lock.json',
    'src-tauri/tauri.conf.json',
    'src-tauri/Cargo.toml',
    'src-tauri/Cargo.lock',
  ]) {
    cpSync(file, join(dir, file))
  }
  process.chdir(dir)
}

test('five version files agree and dependencies are unchanged', (t) => {
  fixture(t)
  const read = (file) => readFileSync(file, 'utf8')
  const lock = read('src-tauri/Cargo.lock')
  stamp('v2.3.4')
  assert.equal(JSON.parse(read('package.json')).version, '2.3.4')
  assert.equal(JSON.parse(read('package-lock.json')).version, '2.3.4')
  assert.equal(JSON.parse(read('package-lock.json')).packages[''].version, '2.3.4')
  assert.equal(JSON.parse(read('src-tauri/tauri.conf.json')).version, '2.3.4')
  assert.match(read('src-tauri/Cargo.toml'), /name = "paper-isle"\nversion = "2.3.4"/)
  assert.equal(
    read('src-tauri/Cargo.lock'),
    lock.replace(/(name = "paper-isle"\nversion = ")[^"]+/, (_, prefix) => prefix + '2.3.4'),
  )
  writeFileSync('src-tauri/Cargo.toml', '')
  assert.throws(() => stamp('v3.0.0'), /mismatch/)
  assert.equal(JSON.parse(read('package.json')).version, '2.3.4')
})

test('only a new main revision auto-releases, retries resume and stale runs fail', (t) => {
  fixture(t)
  const git = (...args) =>
    execFileSync('git', [
      '-c',
      'user.name=Test',
      '-c',
      'user.email=test@example.invalid',
      '-c',
      'commit.gpgsign=false',
      '-c',
      'tag.gpgsign=false',
      ...args,
    ])
  git('init', '-q', '-b', 'main')
  git('commit', '--allow-empty', '-qm', 'first')
  const first = plan('patch', '1')
  assert.equal(first, nextTag('v' + JSON.parse(readFileSync('package.json')).version, 'patch'))
  git('tag', '-a', first, '-m', 'Actions-Run: 1')
  assert.equal(plan('patch', '1'), first)
  assert.equal(plan('patch', '2'), '')
  assert.equal(plan('minor', '3'), nextTag(first, 'minor'))
  git('commit', '--allow-empty', '-qm', 'feat: local agents [manual release]')
  assert.equal(plan('patch', '4'), '')
  assert.equal(plan('minor', '5'), nextTag(first, 'minor'))
  assert.equal(plan('major', '6'), nextTag(first, 'major'))
  git('commit', '--allow-empty', '-qm', 'second')
  assert.equal(plan('patch', '7'), nextTag(first, 'patch'))
  git('tag', 'v8.9.0')
  git('tag', '-a', 'v8.10.0', '-m', 'Actions-Run: 3')
  git('tag', 'v9.0.0-beta')
  assert.equal(plan('minor', '3'), 'v8.10.0')
  assert.equal(plan('major', '4'), 'v9.0.0')
  git('checkout', '-q', '--detach', 'HEAD^')
  assert.throws(() => plan('patch', '5'), /older/)
})
