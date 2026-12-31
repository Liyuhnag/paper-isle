// Stable vX.Y.Z tags are the release history. Only the build checkout is stamped.
import { execFileSync } from 'node:child_process'
import { readFileSync, writeFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'

const stable = /^v(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/
const read = (file: string) => readFileSync(file, 'utf8')
const git = (...args: string[]) => execFileSync('git', args, { encoding: 'utf8' }).trim()

export function nextTag(base: string, bump: string) {
  const match = stable.exec(base)
  const index = ['major', 'minor', 'patch'].indexOf(bump)
  if (!match || index < 0) throw Error('Invalid release tag or increment')
  const parts = match.slice(1).map(Number)
  parts[index]++
  if (!parts.every(Number.isSafeInteger)) throw Error('Release number too large')
  parts.fill(0, index + 1)
  return 'v' + parts.join('.')
}

export function plan(bump: string, runId: string) {
  if (!/^\d+$/.test(runId)) throw Error('Invalid Actions run ID')
  const base = 'v' + JSON.parse(read('package.json')).version
  const tags = git('tag', '--list', 'v*', '--sort=-version:refname')
    .split('\n')
    .filter((t) => stable.test(t))
  const latest = tags[0]
  if (!latest) return nextTag(base, bump)

  // An old retry must never become "latest" over a newer source revision.
  const head = git('rev-parse', 'HEAD')
  const source = git('rev-list', '-1', latest)
  if (git('merge-base', head, source) !== source)
    throw Error('Refusing to release an older or divergent commit')
  const marker = 'Actions-Run: ' + runId
  const previous = git('tag', '--list', latest, '--format=%(contents)').split('\n')
  if (previous.includes(marker)) {
    if (source !== head) throw Error('Run tag does not match this commit')
    return latest
  }
  // Run all main checks but leave publication to workflow_dispatch when the
  // maintainer explicitly requests a manual release in the merge subject.
  if (
    bump === 'patch' &&
    (source === head || git('show', '-s', '--format=%s', head).trimEnd().endsWith('[manual release]'))
  )
    return ''
  return nextTag(latest, bump)
}

export function stamp(tag: string) {
  if (!stable.test(tag)) throw Error('Expected a vX.Y.Z tag')
  const version = tag.slice(1)
  const original = JSON.parse(read('package.json')).version
  // Match just this package, never a dependency with the same version.
  const edits: [string, RegExp][] = [
    ['package.json', /(^  "version": ")([^"]+)"/m],
    ['package-lock.json', /(^  "version": ")([^"]+)"/m],
    ['package-lock.json', /("packages":\s*\{\s*"":\s*\{\s*"name": "paper-isle",\s*"version": ")([^"]+)"/],
    ['src-nsh/Cargo.toml', /(\[package\]\s+name = "paper-isle"\s+version = ")([^"]+)"/],
    ['src-nsh/Cargo.lock', /(\[\[package\]\]\s+name = "paper-isle"\s+version = ")([^"]+)"/],
  ]
  const files = new Map<string, string>()
  for (const [file, pattern] of edits) {
    const text = files.get(file) ?? read(file)
    if (text.match(pattern)?.[2] !== original) throw Error('Version mismatch in ' + file)
    files.set(
      file,
      text.replace(pattern, (_, prefix) => prefix + version + '"'),
    )
  }
  for (const [file, text] of files) writeFileSync(file, text)
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  const [, , command, arg, runId] = process.argv
  if (command === 'plan') console.log('tag=' + plan(arg, runId))
  else if (command === 'stamp') stamp(arg)
  else throw Error('Use plan <patch|minor|major> <run-id> or stamp <tag>')
}
