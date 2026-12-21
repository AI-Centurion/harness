#!/usr/bin/env bash
# Runs a development copy of Harness in a codespace opened from the README's "Open in GitHub Codespaces" link
# (.devcontainer/devcontainer.json), with no Mac involved: the codespace makes the build link's secret itself.
#   bash scripts/codespace.sh start   builds and starts the copy in the background; the codespace runs it at each start
#   bash scripts/codespace.sh link    waits until the copy is up and prints its link; run when a terminal attaches
set -euo pipefail
cd "$(dirname "$0")/.."
dir="$HOME/.harness-build"
secret="$dir/link"
url="$dir/url"
log="$dir/log"

start() {
  mkdir -p "$dir"
  chmod 700 "$dir"
  # One secret per codespace, so the link stays the same when the codespace stops and starts again.
  [ -s "$secret" ] || head -c 32 /dev/urandom | base64 | tr '+/' '-_' | tr -d '=\n' > "$secret"
  # The copy writes a new link file when it is up.
  rm -f "$url"
  setsid nohup bash scripts/dev-copy.sh codespace "$secret" > "$log" 2>&1 < /dev/null &
}

link() {
  echo "Building Harness; the first start in a codespace takes several minutes. Output: $log"
  until [ -s "$url" ]; do
    if ! pgrep -f "scripts/dev-copy.sh|target/debug/harness" > /dev/null; then
      echo "Harness stopped before it was up. The end of $log:" >&2
      tail -20 "$log" >&2
      exit 1
    fi
    sleep 5
  done
  echo
  echo "Harness is running. Open it: $(cat "$url")"
  echo "Before its first worker starts, sign in to Claude Code here: run claude."
}

case "${1:-}" in
  start) start ;;
  link) link ;;
  *) echo "Usage: bash scripts/codespace.sh start|link" >&2; exit 2 ;;
esac
