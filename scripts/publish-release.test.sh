#!/usr/bin/env bash
# Uses only a disposable bare remote and a simulated GitHub CLI.
set -euo pipefail
sandbox=$(mktemp -d)
trap 'rm -rf "$sandbox"' EXIT
mkdir -p "$sandbox/source/artifacts" "$sandbox/bin"
cp scripts/{release.mjs,publish-release.sh} "$sandbox/source/"
cd "$sandbox/source"
printf '{"version":"0.1.0"}\n' > package.json
git init -q -b main
git init -q --bare "$sandbox/remote.git"
git remote add origin "$sandbox/remote.git"
git add package.json
git -c user.name=Test -c user.email=test@example.invalid -c commit.gpgsign=false commit -qm initial
mkdir scripts
mv release.mjs scripts/
cat > "$sandbox/bin/gh" <<'MOCK'
#!/usr/bin/env bash
set -eu
echo "$2" >> calls
case "$2" in
  view) cat draft ;;
  create) echo true > draft ;;
  upload) test -s "$4"; test -s "$5"; test -f ready ;;
  edit)
    if [[ "$4" == --title ]]; then
      test "$6" = --notes-file
      test "$7" = -
      printf '%s' "$5" > published-title
      cat > published-body
    fi
    echo false > draft ;;
  *) exit 2 ;;
esac
MOCK
chmod +x "$sandbox/bin/gh"
export PATH="$sandbox/bin:$PATH"
export GITHUB_REF=refs/heads/main GITHUB_EVENT_NAME=push GITHUB_RUN_ID=123 BUMP=patch TAG=v0.1.1
export GITHUB_SERVER_URL=https://example.invalid GITHUB_REPOSITORY=mock/repo GITHUB_STEP_SUMMARY="$sandbox/summary"
GITHUB_SHA=$(git rev-parse HEAD)
export GITHUB_SHA
archive=Paper-Isle-v0.1.1-macOS-arm64.zip
zip -q "artifacts/$archive" package.json
echo bad > "artifacts/$archive.sha256"
if bash publish-release.sh 2> "$sandbox/rejected"; then exit 1; fi
grep -q 'ZIP checksum mismatch' "$sandbox/rejected"
test -z "$(git tag)"
test ! -e calls
(cd artifacts; shasum -a 256 "$archive" > "$archive.sha256")
if GITHUB_EVENT_NAME=pull_request bash publish-release.sh 2> "$sandbox/rejected"; then exit 1; fi
grep -q 'Invalid event' "$sandbox/rejected"
test -z "$(git tag)"
if bash publish-release.sh; then exit 1; fi
test "$(cat draft)" = true
touch ready
bash publish-release.sh
bash publish-release.sh
test "$(cat draft)" = false
test "$(git rev-list -1 "$TAG")" = "$GITHUB_SHA"
test "$(tr '\n' ' ' < calls)" = 'view create upload view upload edit view '
echo 'Verified publication guards, interrupted upload, retry and duplicate prevention'

# Simulate a manually triggered minor release with an approved changelog.
export TAG=v0.2.0 BUMP=minor GITHUB_EVENT_NAME=workflow_dispatch GITHUB_RUN_ID=124
rm draft
mkdir -p docs/releases
printf '# 纸屿 v0.2.0 · 测试版本\n\n## 变化\n\n- 项目同步\n' > "docs/releases/$TAG.md"
archive="Paper-Isle-$TAG-macOS-arm64.zip"
zip -q "artifacts/$archive" package.json
(cd artifacts; shasum -a 256 "$archive" > "$archive.sha256")
bash publish-release.sh
test "$(cat published-title)" = '纸屿 v0.2.0 · 测试版本'
tail -n +3 "docs/releases/$TAG.md" | cmp - published-body
test "$(cat draft)" = false
echo 'Verified manual minor release with approved title and notes'
