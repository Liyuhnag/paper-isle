#!/usr/bin/env bash
# Produce an independent GitHub Pages tree. Do not package the developer's local editor.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
tag=v0.2.0
output=${1:-dist/site}
if [ -e "$output" ]; then
  echo "Output already exists. Choose a new directory: $output" >&2
  exit 1
fi
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
git archive "$tag" package.json package-lock.json scripts/build.mjs assets src | tar -x -C "$work"
(
  cd "$work"
  npm ci --ignore-scripts --prefer-offline --no-audit --no-fund
  npm run build
)
npm --prefix site run typecheck
mkdir -p "$output/demo"
site/node_modules/.bin/tsc site/site.ts --target es2022 --module none --outDir "$output" --strict --skipLibCheck
cp -R site/assets site/index.html site/site.css site/.nojekyll "$output/"
# The preview font is large. Let the browser render the editor before the full font arrives.
node --input-type=module - "$work" "$output/demo" <<'JS'
import { readFileSync, writeFileSync, copyFileSync } from 'node:fs'
const [work, dest] = process.argv.slice(2)
const preview = readFileSync(work + '/index.html', 'utf8')
const html = preview.replace(/data:font\/woff2;base64,[A-Za-z0-9+/=]+/, 'wenkai.woff2')
if (preview === html) throw new Error('Standalone editor font not found')
copyFileSync(work + '/assets/fonts/LXGWWenKai-Regular.woff2', dest + '/wenkai.woff2')
copyFileSync(work + '/assets/fonts/OFL.txt', dest + '/OFL.txt')
writeFileSync(dest + '/index.html', html)
JS
echo "Built $output with editor preview $tag"
