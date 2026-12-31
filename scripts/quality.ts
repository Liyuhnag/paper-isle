import { execFileSync } from 'node:child_process'
import { lstatSync, mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'

const staged = process.argv[2] === '--staged'
const tools = resolve('node_modules/.bin')
const configs = ['.gitignore', '.editorconfig', '.prettierrc.json', '.oxlintrc.json']
const branchPattern = /^(feat|fix|refactor|perf|test|docs|ci|chore)\/[a-z0-9]+(?:-[a-z0-9]+)*$/

function git(...args: string[]) {
  return execFileSync('git', args, { encoding: 'utf8' })
}

function paths(...args: string[]) {
  return git(...args, '-z')
    .split('\0')
    .filter(Boolean)
}

function checkBranch() {
  // A detached HEAD during a rebase or CI checkout is not a task branch.
  const branch = staged ? git('branch', '--show-current').trim() : process.env.GITHUB_HEAD_REF
  if (!branch || branchPattern.test(branch)) return
  if (branch === 'main') throw Error('请先创建任务分支，禁止直接提交到 main。')
  throw Error('分支名应使用 类型/简短描述，例如 fix/table-width。详见 docs/development.md。')
}

function checkFiles(directory: string, files: string[]) {
  const run = (cmd: string, args: string[]) => execFileSync(cmd, args, { cwd: directory, stdio: 'inherit' })
  const ignored = paths(
    'ls-files',
    '--cached',
    '--ignored',
    '--exclude-from=' + join(directory, '.gitignore'),
  )
  if (ignored.length) throw Error('请取消暂存以下本地文件\n' + ignored.join('\n'))

  const sources = files
    .filter((file) => lstatSync(join(directory, file), { throwIfNoEntry: false })?.isFile())
    .map((file) => './' + file)
  const js = sources.filter((file) => /\.[cm]?[jt]sx?$/.test(file))
  const rust = sources.filter((file) => file.endsWith('.rs'))
  const formatted = sources.filter(
    (file) => /\.(?:[cm]?[jt]sx?|css|json|ya?ml)$/.test(file) && !file.endsWith('/package-lock.json'),
  )
  for (const file of sources) {
    if (file.endsWith('.json')) {
      const content = readFileSync(join(directory, file), 'utf8')
      try {
        JSON.parse(content)
      } catch {
        throw Error('JSON 语法错误，请检查 ' + file)
      }
    }
    if (file.endsWith('.sh') || file.startsWith('./.githooks/')) run('bash', ['-n', file])
  }
  if (js.length) run(join(tools, 'oxlint'), ['--deny-warnings', ...js])
  if (formatted.length) run(join(tools, 'prettier'), ['--check', ...formatted])
  if (rust.length) run('rustfmt', ['--check', '--edition', '2024', '--config', 'skip_children=true', ...rust])
}

function checkStaged() {
  execFileSync('git', ['diff', '--cached', '--check'], { stdio: 'inherit' })
  const files = paths('diff', '--cached', '--name-only', '--no-renames', '--diff-filter=ACMT')
  if (!files.length) return

  // Read the index as-is. No stash, working-tree edits, or re-staging of partially added files.
  const directory = mkdtempSync(join(tmpdir(), 'paper-isle-staged-'))
  try {
    const tracked = new Set(paths('ls-files', '--cached'))
    const inputs = new Set([...files, ...configs.filter((file) => tracked.has(file))])
    execFileSync('git', ['checkout-index', '--prefix=' + directory + '/', '-z', '--stdin'], {
      input: [...inputs].join('\0') + '\0',
    })
    checkFiles(directory, files)
  } finally {
    rmSync(directory, { recursive: true, force: true })
  }
}

try {
  checkBranch()
  if (staged) checkStaged()
  else if (process.argv[2] === '--all')
    checkFiles(process.cwd(), paths('ls-files', '--cached', '--others', '--exclude-standard'))
  else throw Error('请选择 --staged 或 --all')
} catch (error) {
  console.error(error instanceof Error ? error.message : error)
  if (error instanceof Error && 'code' in error && error.code === 'ENOENT')
    console.error('请检查 Node.js、Rust 工具链并运行 npm ci。')
  process.exitCode = 1
}
