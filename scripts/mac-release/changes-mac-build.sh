#!/bin/bash
# Prints the files changed between two commits that could break the Mac build while the Linux checks pass; check.yml
# builds the Mac app for a pull request only when there are any. A Rust file counts when it has Mac-only code, before or
# after the change: it names `target_os`, or is itself called macos. Any other file counts unless it is named below: the
# Mac build leaves it out, or uses it just as the Linux checks do.
#
# Not noticed: a change in shared Rust code that breaks Mac-only code in a file the change leaves alone. The build on
# main shows that one.
#
# Usage: changes-mac-build.sh <base commit> <head commit>
set -euo pipefail

base=$1
head=$2

# Whether the Rust file at path $1 has Mac-only code in the base or the head commit.
has_mac_only_code() {
  [[ $1 =~ (^|/)macos(/|\.rs$) ]] && return
  local commit
  for commit in "$base" "$head"; do
    # The file is missing from one of the two when the change adds or deletes it.
    git cat-file -e "$commit:$1" 2>/dev/null || continue
    git grep -q target_os "$commit" -- ":(top,literal)$1" && return
  done
  return 1
}

changed=$(git -c core.quotePath=false diff --name-only --no-renames "$base" "$head")
while IFS= read -r file; do
  case $file in
    '' | src/* | e2e/* | relay/* | github-runner/* | docs/* | prompts/* | skills/* | scripts/*.js) ;;
    # The workflow and the actions that build the Mac app, then the others.
    .github/workflows/check.yml | .github/actions/mac-cross-tools/* | .github/actions/rust-cache/*) echo "$file" ;;
    .github/*) ;;
    # The Mac build compiles no tests.
    */tests.rs | */tests/* | */testdata/*) ;;
    *.rs)
      # Build scripts run on the system that builds, and choose what the Mac app links to.
      if [[ $file == src-tauri/build.rs ]] || has_mac_only_code "$file"; then echo "$file"; fi
      ;;
    *.md) if [[ $file == */* ]]; then echo "$file"; fi ;;
    *) echo "$file" ;;
  esac
done <<< "$changed"
