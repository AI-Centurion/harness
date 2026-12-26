#!/bin/sh
# Commits pictures to the pr-images branch of the GitHub repository this folder belongs to, on top of those already
# there, and prints the Markdown that shows them. Run as `sh publish.sh <file>...` by `harness-command publish-images`, on
# the Mac (publish_images.rs) and on a GitHub runner (github-runner/bin/harness-command). The branch shares no history with
# the others, so a pull request never holds its own pictures.
set -eu

branch=pr-images
most_bytes=10485760 # Harness shows no larger one (git/pr_files.rs IMAGE_MAX).
attempts=5

fail() {
  echo "$1" >&2
  exit 1
}

[ $# -gt 0 ] || fail "Usage: harness-command publish-images <file>..."
for file in "$@"; do
  [ -f "$file" ] || fail "$file is not a file."
  case "$file" in
    *.png | *.jpg | *.jpeg | *.gif | *.webp) ;;
    *) fail "$file is not a picture's name: it must end in .png, .jpg, .jpeg, .gif or .webp." ;;
  esac
  [ "$(wc -c <"$file")" -le "$most_bytes" ] || fail "$file is larger than 10 MB."
done

repository=$(gh repo view --json nameWithOwner --jq .nameWithOwner) || fail "Could not read which GitHub repository this folder belongs to."
url="https://github.com/$repository.git"
folder=$(mktemp -d)
trap 'rm -rf "$folder"' EXIT

# Signs in to GitHub with gh's login only, and never asks.
in_folder() {
  GIT_TERMINAL_PROMPT=0 git -C "$folder" -c credential.helper= -c credential.helper='!gh auth git-credential' "$@"
}

in_folder init -q --initial-branch="$branch"
# Names no other run picks: the time, a random number and the picture's place in the list.
stamp="$(date +%s)-$(od -An -N4 -tx1 /dev/urandom | tr -d ' \n')"
number=0
markdown=""
for file in "$@"; do
  number=$((number + 1))
  name=$(basename "$file" | tr -c 'A-Za-z0-9._\n-' '-')
  cp "$file" "$folder/$stamp-$number-$name"
  # Unlike raw.githubusercontent.com, this address also shows in a private repository, to a reader signed in to GitHub.
  markdown="$markdown![${name%.*}](https://github.com/$repository/blob/$branch/$stamp-$number-$name?raw=true)
"
done

attempt=1
while :; do
  # Starts from the branch as it is now. The earlier pictures stay in the index, so the commit keeps them, but not in the
  # folder.
  if [ -n "$(in_folder ls-remote --heads "$url" "refs/heads/$branch")" ]; then
    in_folder fetch -q --depth=1 "$url" "refs/heads/$branch"
    in_folder reset -q FETCH_HEAD
  fi
  in_folder add -- "$stamp"-*
  # [skip ci]: the push starts no checks and no preview deploys.
  in_folder -c user.name=Harness -c user.email=harness@users.noreply.github.com -c commit.gpgsign=false \
    commit -q -m "Pictures for a pull request [skip ci]"
  if said=$(in_folder push -q "$url" "HEAD:refs/heads/$branch" 2>&1); then break; fi
  # Another worker may have pushed first.
  [ "$attempt" -lt "$attempts" ] || fail "Could not push the pictures to $repository: $said"
  attempt=$((attempt + 1))
  # Drops the refused commit; its pictures stay in the folder for the next one.
  in_folder update-ref -d HEAD
  sleep 1
done
printf '%s' "$markdown"
