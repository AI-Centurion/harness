#!/bin/sh
# `npm run e2e` and `npm run e2e:update`: the browser checks of e2e/, with Playwright's arguments passed through. The
# screenshots are those of GitHub's Linux runners (.github/workflows/e2e.yml), so only Linux writes them; elsewhere
# playwright.config.ts compares none.
set -e

for argument in "$@"; do
  case "$argument" in
    -u | --update-snapshots | --update-snapshots=*)
      if [ "$(uname)" != Linux ]; then
        echo 'The screenshots are taken on Linux, so none were written. Write them on GitHub with:'
        echo '  harness-command run-on-github "npm run e2e:update"'
        exit 1
      fi
      ;;
  esac
done

# On the Mac, one run at a time with the others in this Mac's working trees and `harness-command check`
# (harness-core/src/check.rs), which hold the same lock file.
if [ "$(uname)" = Darwin ]; then
  echo 'Waiting for any other checks on this Mac to finish.'
  mkdir -p ~/harness-harness/caches
  exec lockf -k ~/harness-harness/caches/.check.lock playwright test "$@"
fi
exec playwright test "$@"
