#!/bin/sh
set -eu

# npm also runs prepare in CI and when installing from a source archive.
if [ -n "${CI:-}" ] || [ ! -e .git ]; then
  exit 0
fi

if path=$(git config --get core.hooksPath); then
  if [ "$path" != .githooks ]; then
    echo "保留现有 core.hooksPath ($path)。请在原 pre-commit 中调用 npm run check:staged。" >&2
  fi
  exit 0
fi

# Changing core.hooksPath would disable every existing Git hook.
for hook in "$(git rev-parse --git-path hooks)"/*; do
  case "$hook" in *.sample) continue ;; esac
  if [ -f "$hook" ] && [ -x "$hook" ]; then
    echo "保留已有的 ${hook}。请在原 pre-commit 中调用 npm run check:staged。" >&2
    exit 0
  fi
done
git config --local core.hooksPath .githooks
