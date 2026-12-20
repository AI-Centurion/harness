#!/usr/bin/env bash
# Builds a filed Harness issue in a cloud environment (a GitHub Codespace or a Claude Code cloud session) and keeps a
# headless development copy of Harness running, which the contributor opens through its build link
# (src-tauri/src/remote/build_link.rs). Harness on the Mac runs it from the fork's clone (src-tauri/src/tools/contribute):
#   bash scripts/cloud-build.sh <issue number> <branch>
# It reads the build link's secret from ~/.harness-build/link, which the Mac wrote there, and never prints it.
set -euo pipefail
issue="$1"
branch="$2"
cd "$(dirname "$0")/.."
link="$HOME/.harness-build/link"
[ -s "$link" ] || { echo "No build link secret in $link." >&2; exit 1; }

# The issue's branch, made from the fork's main the first time and pushed, so the copy's workers can open pull
# requests into it and the Mac can open the issue's pull request from it.
git fetch origin
if git rev-parse --verify --quiet "refs/heads/$branch" >/dev/null; then
  git checkout "$branch"
elif git rev-parse --verify --quiet "refs/remotes/origin/$branch" >/dev/null; then
  git checkout -b "$branch" --track "origin/$branch"
else
  git checkout -b "$branch" origin/main
fi
git push --set-upstream origin "$branch"

# What the environment may lack: WebKitGTK for Tauri, Xvfb for the hidden window, tmux, gh and Claude Code for the
# copy's workers, and Rust.
packages="libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev tmux xvfb xauth gh"
missing=$(for p in $packages; do dpkg -s "$p" >/dev/null 2>&1 || echo "$p"; done)
if [ -n "$missing" ]; then
  sudo apt-get update
  # shellcheck disable=SC2086
  sudo apt-get install -y --no-install-recommends $missing
fi
if ! command -v cargo >/dev/null; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
  # shellcheck source=/dev/null
  . "$HOME/.cargo/env"
fi
command -v claude >/dev/null || npm install -g @anthropic-ai/claude-code

# The browser gets its pages from dist/, as a development build embeds none.
npm ci
npm run build
# HARNESS_DEV at build time gives the copy a data folder, and so a database, of its own.
HARNESS_DEV="$issue" cargo build -p harness
export HARNESS_DEV="$issue" HARNESS_DEV_REPO="$PWD" HARNESS_HEADLESS=1 HARNESS_DEV_LINK="$link"
exec xvfb-run --auto-servernum target/debug/harness
