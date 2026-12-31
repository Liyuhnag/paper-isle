import assert from 'node:assert/strict'
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test from 'node:test'
import { stamp } from './release.ts'

function fixture(t: import('node:test').TestContext) {
  const root = process.cwd()
  const dir = mkdtempSync(join(tmpdir(), 'paper-isle-version-'))
  t.after(() => {
    process.chdir(root)
    rmSync(dir, { recursive: true, force: true })
  })
  mkdirSync(join(dir, 'src-nsh'))
  for (const file of ['package.json', 'package-lock.json', 'src-nsh/Cargo.toml', 'src-nsh/Cargo.lock']) {
    cpSync(file, join(dir, file))
  }
  process.chdir(dir)
}

test('four version files agree and dependencies are unchanged', (t) => {
  fixture(t)
  const read = (file: string) => readFileSync(file, 'utf8')
  const lock = read('src-nsh/Cargo.lock')
  stamp('v2.3.4', '.')
  assert.equal(JSON.parse(read('package.json')).version, '2.3.4')
  assert.equal(JSON.parse(read('package-lock.json')).version, '2.3.4')
  assert.equal(JSON.parse(read('package-lock.json')).packages[''].version, '2.3.4')
  assert.match(read('src-nsh/Cargo.toml'), /name = "paper-isle"\nversion = "2.3.4"/)
  assert.equal(
    read('src-nsh/Cargo.lock'),
    lock.replace(/(name = "paper-isle"\nversion = ")[^"]+/, (_, prefix) => prefix + '2.3.4'),
  )
  writeFileSync('src-nsh/Cargo.toml', '')
  assert.throws(() => stamp('v3.0.0', '.'), /mismatch/)
  assert.equal(JSON.parse(read('package.json')).version, '2.3.4')
})
