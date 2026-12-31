#!/usr/bin/env bash
# Publish only the independently built static tree to the repository's Pages branch.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
if [ -n "$(git status --porcelain -- site scripts/{build-site.sh,publish-site.sh,test-site.mjs})" ]; then
  echo "Commit the site sources and scripts before publishing." >&2
  exit 1
fi
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
bash scripts/build-site.sh "$work/public"
node scripts/test-site.mjs "$work/public"

# Keep the current checkout, index, and any unrelated edits intact.
source=$(git rev-parse --short HEAD)
parent=''
if [ -n "$(git ls-remote --heads origin refs/heads/gh-pages)" ]; then
  git fetch origin refs/heads/gh-pages
  parent=$(git rev-parse FETCH_HEAD)
fi
export GIT_INDEX_FILE="$work/pages.index"
git read-tree HEAD:site
git --work-tree="$work/public" add --force -- demo
tree=$(git write-tree)
if [ -n "$parent" ] && [ "$tree" = "$(git rev-parse "$parent^{tree}")" ]; then
  echo "The Pages branch already contains this build."
  exit 0
fi
commit=$(git commit-tree "$tree" ${parent:+-p "$parent"} -m "deploy: publish Paper Isle site from $source")
git push origin "$commit:refs/heads/gh-pages"
