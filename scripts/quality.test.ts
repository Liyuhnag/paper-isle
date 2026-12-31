import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { chmodSync, cpSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import test, { type TestContext } from 'node:test'

// Real commits in a throwaway repository verify Git's index handling and hook permissions.
function repo(t: TestContext, branch = 'chore/check-hooks') {
  const cwd = mkdtempSync(join(tmpdir(), 'isle-hooks-'))
  t.after(() => rmSync(cwd, { recursive: true, force: true }))
  const env: NodeJS.ProcessEnv = {
    ...process.env,
    CI: '',
    GITHUB_HEAD_REF: '',
    GIT_CONFIG_GLOBAL: '/dev/null',
    GIT_CONFIG_NOSYSTEM: '1',
  }
  for (const key of ['GIT_DIR', 'GIT_INDEX_FILE', 'GIT_WORK_TREE', 'GIT_COMMON_DIR']) delete env[key]
  const run = (cmd: string, ...args: string[]) =>
    execFileSync(cmd, args, { cwd, env, encoding: 'utf8', stdio: 'pipe' })
  const git = (...args: string[]) => run('git', ...args)
  const install = () => run('sh', 'scripts/install-hooks.sh')
  const write = (file: string, text: string) => writeFileSync(join(cwd, file), text)
  const commit = () => git('commit', '-qm', 'test: check hooks')
  git('init', '-q', '-b', branch)
  git('config', 'user.email', 'test@example.invalid')
  git('config', 'user.name', 'Test')
  for (const file of [
    '.gitignore',
    '.editorconfig',
    '.prettierrc.json',
    '.oxlintrc.json',
    '.githooks/pre-commit',
    'scripts/quality.ts',
    'scripts/install-hooks.sh',
  ]) {
    cpSync(file, join(cwd, file))
  }
  git('add', '.')
  symlinkSync(resolve('node_modules'), join(cwd, 'node_modules'), 'dir')
  return { cwd, env, git, run, install, write, commit }
}

test('install skips CI and preserves existing hooks', (t) => {
  const { cwd, env, git, install, write } = repo(t)
  env.CI = 'true'
  install()
  assert.equal(git('rev-parse', '--git-path', 'hooks/pre-commit').trim(), '.git/hooks/pre-commit')
  env.CI = ''
  write('.git/hooks/pre-push', '#!/bin/sh\nexit 0\n')
  chmodSync(join(cwd, '.git/hooks/pre-push'), 0o755)
  install()
  assert.equal(git('rev-parse', '--git-path', 'hooks/pre-commit').trim(), '.git/hooks/pre-commit')
  git('config', 'core.hooksPath', '.custom-hooks')
  install()
  assert.equal(git('config', '--get', 'core.hooksPath').trim(), '.custom-hooks')
})

test('main and unsupported branch names are blocked, valid task branch can commit', (t) => {
  const { git, install, commit } = repo(t, 'main')
  install()
  install()
  assert.equal(git('config', '--local', '--get', 'core.hooksPath').trim(), '.githooks')
  assert.throws(commit, /禁止直接提交到 main/)
  git('branch', '-m', 'tmp')
  assert.throws(commit, /分支名/)
  git('branch', '-m', 'fix/editor-123')
  commit()
})

test('CI validates the PR source even with no Git hooks installed', (t) => {
  const { env, run } = repo(t)
  env.GITHUB_HEAD_REF = 'BAD-name'
  assert.throws(() => run('node', 'scripts/quality.ts', '--all'), /分支名/)
  env.GITHUB_HEAD_REF = 'feat/custom-theme'
  run('node', 'scripts/quality.ts', '--all')
})

test('staged content wins in both directions and the worktree stays untouched', (t) => {
  const { cwd, git, install, write, commit } = repo(t)
  install()
  const path = 'scripts/部分 暂存.ts'
  const valid = 'export const value = 42\n'
  const invalid = 'export const value = (\n'
  write(path, valid)
  git('add', '--', path)
  write(path, invalid)
  commit()
  assert.equal(git('show', 'HEAD:' + path), valid)
  assert.equal(readFileSync(join(cwd, path), 'utf8'), invalid)
  git('add', '--', path)
  write(path, valid)
  assert.throws(commit, /oxlint/)
  assert.equal(git('show', ':' + path), invalid)
  assert.equal(readFileSync(join(cwd, path), 'utf8'), valid)
})

test('ignore local files even on forced add, keep sample configuration and locks', (t) => {
  const { git, install, write, commit } = repo(t)
  install()
  for (const file of [
    'agent.md',
    'AGENTS.md',
    '.env.local',
    'signing.p12',
    'release/build.zip',
    'src-nsh/target/debug/app',
  ]) {
    assert.equal(git('check-ignore', '--', file).trim(), file)
  }
  for (const file of ['.env.example', 'package-lock.json', 'Cargo.lock']) {
    write(file, '{}\n')
    git('add', '--', file)
  }
  commit()
  for (const file of ['agent.md', '.env.local', 'private.key']) {
    write(file, 'local only\n')
    git('add', '-f', '--', file)
    assert.throws(commit, /请取消暂存以下本地文件/)
    git('restore', '--staged', '--', file)
  }
})

test('invalid whitespace, TS formatting, JSON, shell and Rust fail before commit', (t) => {
  const { git, install, write, commit } = repo(t)
  install()
  commit()
  for (const [file, contents, failure] of [
    ['note.md', 'trailing  \n', /diff --cached --check/],
    ['app.ts', 'export const x=1;\n', /prettier/],
    ['debug.ts', 'debugger\n', /oxlint/],
    ['settings.json', '{bad}\n', /JSON/],
    ['deploy.sh', 'if then\n', /bash -n/],
    ['main.rs', 'fn main(){}\n', /rustfmt/],
  ] as const) {
    write(file, contents)
    git('add', '--', file)
    assert.throws(commit, failure)
    git('restore', '--staged', '--', file)
  }
})
