// Use a disposable bare remote. No GitHub credentials or external network calls.
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test from 'node:test'
import { publish } from './publish-release.ts'

test('release guards, interrupted draft, retries, duplicate prevention and approved notes', (t) => {
  const cwd = process.cwd()
  const sandbox = mkdtempSync(join(tmpdir(), 'paper-isle-publish-'))
  t.after(() => {
    process.chdir(cwd)
    rmSync(sandbox, { recursive: true, force: true })
  })
  process.chdir(sandbox)
  const git = (...args: string[]) => execFileSync('git', args, { encoding: 'utf8' }).trim()
  git('init', '-q', '--bare', 'remote.git')
  git('init', '-q', '-b', 'main', 'source')
  process.chdir('source')
  git('remote', 'add', 'origin', '../remote.git')
  writeFileSync('package.json', '{"version":"0.1.0"}\n')
  git('add', 'package.json')
  git(
    '-c',
    'user.name=Test',
    '-c',
    'user.email=test@example.invalid',
    '-c',
    'commit.gpgsign=false',
    'commit',
    '-qm',
    'initial',
  )
  git('config', 'tag.gpgsign', 'false')
  const env = {
    GITHUB_REF: 'refs/heads/main',
    GITHUB_EVENT_NAME: 'push',
    GITHUB_RUN_ID: '123',
    GITHUB_SHA: git('rev-parse', 'HEAD'),
    GITHUB_SERVER_URL: 'https://example.invalid',
    GITHUB_REPOSITORY: 'mock/repo',
    GITHUB_STEP_SUMMARY: join(sandbox, 'summary'),
    TAG: 'v0.1.1',
    BUMP: 'patch',
  }
  mkdirSync('artifacts')
  const archive = () => 'Paper-Isle-' + env.TAG + '-macOS-arm64.zip'
  function prepare() {
    execFileSync('zip', ['-q', 'artifacts/' + archive(), 'package.json'])
    const checksum = execFileSync('shasum', ['-a', '256', archive()], { cwd: 'artifacts' })
    writeFileSync('artifacts/' + archive() + '.sha256', checksum)
  }
  let ready = false
  const calls: string[] = []
  const drafts = new Map<string, boolean>()
  let published: { title: string; body?: string } | undefined
  const mock = ([command, tag, ...args]: string[], body?: string) => {
    calls.push(command)
    switch (command) {
      case 'view':
        return drafts.get(tag)?.toString()
      case 'create':
        assert(args.includes('--draft') && args.includes('--verify-tag'))
        drafts.set(tag, true)
        break
      case 'upload':
        assert.equal(drafts.get(tag), true)
        assert(statSync(args[0]).size && statSync(args[1]).size)
        if (!ready) throw Error('Interrupted upload')
        break
      case 'edit':
        assert(args.includes('--draft=false') && args.includes('--latest'))
        if (args[0] === '--title') {
          assert.deepEqual(args.slice(2, 4), ['--notes-file', '-'])
          published = { title: args[1], body }
        }
        drafts.set(tag, false)
        break
      default:
        assert.fail(command)
    }
    return ''
  }
  writeFileSync('artifacts/' + archive() + '.sha256', 'bad')
  execFileSync('zip', ['-q', 'artifacts/' + archive(), 'package.json'])
  assert.throws(() => publish(env, mock), /ZIP checksum mismatch/)
  prepare()
  assert.throws(() => publish({ ...env, GITHUB_EVENT_NAME: 'pull_request' }, mock), /Invalid event/)
  assert.throws(() => publish({ ...env, GITHUB_REF: 'refs/heads/topic' }, mock), /require main/)
  assert.throws(() => publish({ ...env, GITHUB_SHA: 'wrong' }, mock), /Unexpected source revision/)
  assert.throws(() => publish({ ...env, TAG: 'v1.0.0' }, mock), /Release plan changed/)
  assert.equal(git('tag'), '')
  assert.deepEqual(calls, [])
  assert.throws(() => publish(env, mock), /Interrupted upload/)
  assert.equal(drafts.get(env.TAG), true)
  ready = true
  publish(env, mock)
  publish(env, mock)
  assert.equal(drafts.get(env.TAG), false)
  assert.equal(git('rev-list', '-1', env.TAG), env.GITHUB_SHA)
  assert.deepEqual(calls, ['view', 'create', 'upload', 'view', 'upload', 'edit', 'view'])

  Object.assign(env, {
    TAG: 'v0.2.0',
    BUMP: 'minor',
    GITHUB_EVENT_NAME: 'workflow_dispatch',
    GITHUB_RUN_ID: '124',
  })
  const title = '纸屿 v0.2.0 · 测试版本'
  const body = '## 变化\n\n- 项目同步\n'
  mkdirSync('docs/releases', { recursive: true })
  writeFileSync('docs/releases/' + env.TAG + '.md', '# ' + title + '\n\n' + body)
  prepare()
  publish(env, mock)
  assert.deepEqual(published, { title, body })
  assert.equal(drafts.get(env.TAG), false)
  assert.match(readFileSync(env.GITHUB_STEP_SUMMARY, 'utf8'), /mock\/repo\/releases\/tag\/v0\.2\.0/)
})
