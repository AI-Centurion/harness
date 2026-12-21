#!/usr/bin/env bash
# Builds Harness from this clone and runs it headless under Xvfb, as a development copy with a database of its own,
# reached through the build link the secret in <secret file> gives (src-tauri/src/dev_mode.rs). The cloud build of an
# issue (scripts/cloud-build.sh) and a codespace opened from the README (scripts/codespace.sh) run it:
#   bash scripts/dev-copy.sh <data folder name> <secret file>
# A caller that exports HARNESS_DEV as an issue's number gets that issue proposed in the copy's queue.
set -euo pipefail
name="$1"
link="$2"
cd "$(dirname "$0")/.."

# The browser gets its pages from dist/, as a development build embeds none.
npm ci
npm run build
# HARNESS_DEV at build time gives the copy a data folder, and so a database, of its own.
HARNESS_DEV="$name" cargo build -p harness
export HARNESS_DEV_REPO="$PWD" HARNESS_HEADLESS=1 HARNESS_DEV_LINK="$link"
exec xvfb-run --auto-servernum target/debug/harness
