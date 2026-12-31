// CI runs this file before installing dependencies. Use only Node built-ins.
import { execFileSync, spawnSync } from 'node:child_process'
import { appendFileSync, existsSync, readFileSync } from 'node:fs'
import { pathToFileURL } from 'node:url'
import { plan } from './release.ts'

type Github = (args: string[], input?: string) => string | undefined

const gh: Github = (args, input) => {
  const result = spawnSync('gh', ['release', ...args], { encoding: 'utf8', input })
  if (result.error) throw result.error
  if (result.status === 0) return result.stdout.trim()
  if (args[0] === 'view' && result.status === 1) return undefined
  throw Error(result.stderr.trim() || 'GitHub CLI failed')
}

export function publish(env: NodeJS.ProcessEnv, github: Github) {
  const { TAG: tag, GITHUB_SHA: sha, GITHUB_RUN_ID: runId, BUMP: bump } = env
  const git = (...args: string[]) => execFileSync('git', args, { encoding: 'utf8' }).trim()
  if (env.GITHUB_REF !== 'refs/heads/main') throw Error('Releases require main')
  if (env.GITHUB_EVENT_NAME !== 'push' && env.GITHUB_EVENT_NAME !== 'workflow_dispatch')
    throw Error('Invalid event')
  if (!tag || !/^v\d+\.\d+\.\d+$/.test(tag)) throw Error('Invalid tag')
  if (!sha || git('rev-parse', 'HEAD') !== sha) throw Error('Unexpected source revision')
  // Recheck the release plan on retries before writing tags or uploading assets.
  if (!runId || !bump || plan(bump, runId) !== tag)
    throw Error('Release plan changed. Rebuild from the current main branch.')
  const summary = env.GITHUB_STEP_SUMMARY
  if (!summary) throw Error('Missing GitHub step summary')

  const archive = 'Paper-Isle-' + tag + '-macOS-arm64.zip'
  const artifact = 'artifacts/' + archive
  const actual = execFileSync('shasum', ['-a', '256', archive], { cwd: 'artifacts', encoding: 'utf8' })
  if (actual.trimEnd() !== readFileSync(artifact + '.sha256', 'utf8').trimEnd())
    throw Error('ZIP checksum mismatch')
  execFileSync('unzip', ['-tq', artifact])

  const marker = 'Actions-Run: ' + runId
  const ref = 'refs/tags/' + tag
  if (git('tag', '--list', tag)) {
    if (git('rev-list', '-1', ref) !== sha) throw Error('Tag points to another commit')
    if (!git('tag', '--list', tag, '--format=%(contents)').split('\n').includes(marker))
      throw Error('Tag belongs to another run')
  } else {
    git(
      '-c',
      'user.name=github-actions[bot]',
      '-c',
      'user.email=41898282+github-actions[bot]@users.noreply.github.com',
      'tag',
      '-a',
      tag,
      sha,
      '-m',
      'Paper Isle ' + tag,
      '-m',
      marker,
    )
    git('push', 'origin', ref)
  }

  // Resume an interrupted draft, never replace assets of a published release.
  const draft = github(['view', tag, '--json', 'isDraft', '--jq', '.isDraft'])
  if (draft === 'false') return
  if (draft === undefined) {
    github([
      'create',
      tag,
      '--verify-tag',
      '--draft',
      '--title',
      '纸屿 ' + tag,
      '--generate-notes',
      '--notes',
      '适用于 Apple Silicon Mac，要求 macOS 14 或更高版本。下载 ZIP 后解压，将「纸屿.app」拖到「应用程序」。当前使用临时签名，尚未进行 Apple 公证。校验文件与安装包一同提供。',
    ])
  } else if (draft !== 'true') throw Error('Unexpected release state')
  github(['upload', tag, artifact, artifact + '.sha256', '--clobber'])
  const notes = 'docs/releases/' + tag + '.md'
  const edit = ['edit', tag]
  let body: string | undefined
  if (existsSync(notes)) {
    const [title, , ...lines] = readFileSync(notes, 'utf8').split(/\r?\n/)
    if (!title.startsWith('# 纸屿 ' + tag + ' ')) throw Error('Unexpected release notes title')
    edit.push('--title', title.slice(2), '--notes-file', '-')
    body = lines.join('\n')
  }
  github([...edit, '--draft=false', '--latest'], body)
  const url = env.GITHUB_SERVER_URL + '/' + env.GITHUB_REPOSITORY + '/releases/tag/' + tag
  appendFileSync(summary, '### [纸屿 ' + tag + '](' + url + ')\n')
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) publish(process.env, gh)
