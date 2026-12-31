// Stable vX.Y.Z tags are the release history. Only the build checkout is stamped.
import { execFileSync } from 'node:child_process'
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const stable = /^v(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/
const git = (...args: string[]) => execFileSync('git', args, { encoding: 'utf8' }).trim()

export function releaseSource(tag: string) {
  if (!stable.test(tag)) throw Error('请指定版本号，例如 npm run release -- v0.3.1')
  git('fetch', '--tags', 'origin', 'refs/heads/main:refs/remotes/origin/main')
  const sha = git('rev-parse', 'refs/remotes/origin/main')
  const latest = git('tag', '--list', 'v*', '--sort=-version:refname')
    .split('\n')
    .find((value) => stable.test(value))
  if (latest) {
    const parts = tag.slice(1).split('.').map(BigInt)
    const previous = latest.slice(1).split('.').map(BigInt)
    const index = parts.findIndex((n, i) => n !== previous[i])
    if (index < 0 || parts[index] < previous[index]) throw Error('版本号必须高于 ' + latest)
    git('merge-base', '--is-ancestor', 'refs/tags/' + latest, sha)
  }
  return sha
}

export function stamp(tag: string, directory: string) {
  const read = (file: string) => readFileSync(join(directory, file), 'utf8')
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
  for (const [file, text] of files) writeFileSync(join(directory, file), text)
}
