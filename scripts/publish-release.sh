#!/usr/bin/env bash
set -euo pipefail

fail() { echo "::error::$1" >&2; exit 1; }

[[ "$GITHUB_REF" == refs/heads/main ]] || fail 'Releases require main'
[[ "$GITHUB_EVENT_NAME" == push || "$GITHUB_EVENT_NAME" == workflow_dispatch ]] || fail 'Invalid event'
[[ "$TAG" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail 'Invalid tag'
[[ "$(git rev-parse HEAD)" == "$GITHUB_SHA" ]] || fail 'Unexpected source revision'
# Recheck tags at publication time, including when GitHub reruns only failed jobs.
[[ "$(node scripts/release.mjs plan "$BUMP" "$GITHUB_RUN_ID")" == "tag=$TAG" ]] || {
  echo "::error::Release plan changed. Rebuild from the current main branch."
  exit 1
}

archive="Paper-Isle-${TAG}-macOS-arm64.zip"
(
  cd artifacts
  actual=$(shasum -a 256 "$archive")
  expected=$(cat "$archive.sha256")
  [[ "$actual" == "$expected" ]] || fail 'ZIP checksum mismatch'
  unzip -tq "$archive"
)

if git show-ref --verify --quiet "refs/tags/$TAG"; then
  [[ "$(git rev-list -1 "$TAG")" == "$GITHUB_SHA" ]] || fail 'Tag points to another commit'
  git tag --list "$TAG" --format='%(contents)' | grep -Fxq "Actions-Run: $GITHUB_RUN_ID"
else
  git -c user.name='github-actions[bot]' -c user.email='41898282+github-actions[bot]@users.noreply.github.com' \
    tag -a "$TAG" "$GITHUB_SHA" -m "Paper Isle $TAG" -m "Actions-Run: $GITHUB_RUN_ID"
  git push origin "refs/tags/$TAG"
fi

# An interrupted run may have pushed the tag or uploaded part of a draft.
# Never replace assets on an already published release.
if draft=$(gh release view "$TAG" --json isDraft --jq .isDraft 2>/dev/null); then
  if [[ "$draft" == false ]]; then
    echo "Already published $TAG"
    exit 0
  fi
  [[ "$draft" == true ]] || fail 'Unexpected release state'
else
  gh release create "$TAG" --verify-tag --draft --title "纸屿 $TAG" --generate-notes \
    --notes "适用于 Apple Silicon Mac，要求 macOS 13 或更高版本。下载 ZIP 后解压，将「纸屿.app」拖到「应用程序」。当前使用临时签名，尚未进行 Apple 公证。校验文件与安装包一同提供。"
fi
gh release upload "$TAG" "artifacts/$archive" "artifacts/$archive.sha256" --clobber
notes="docs/releases/$TAG.md"
if [[ -f "$notes" ]]; then
  # Set the approved copy even when resuming a partially uploaded draft.
  title=$(head -n 1 "$notes")
  [[ "$title" == "# 纸屿 $TAG "* ]] || fail 'Unexpected release notes title'
  tail -n +3 "$notes" | gh release edit "$TAG" --title "${title#\# }" --notes-file - --draft=false --latest
else
  gh release edit "$TAG" --draft=false --latest
fi
echo "### [纸屿 $TAG]($GITHUB_SERVER_URL/$GITHUB_REPOSITORY/releases/tag/$TAG)" >> "$GITHUB_STEP_SUMMARY"
