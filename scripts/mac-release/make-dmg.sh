#!/bin/sh
# Makes a compressed .dmg holding Harness.app and a link to /Applications, without a Mac. Needs mkfs.hfsplus (the
# hfsprogs package) and libdmg-hfsplus's hfsplus and dmg (.github/actions/mac-cross-tools).
# Usage: make-dmg.sh <folder that holds only Harness.app> <dmg>
set -eu
image=$(mktemp)
# The files' size and room for the file system's own tables.
truncate -s "$(($(du -sm "$1" | cut -f1) + 20))M" "$image"
mkfs.hfsplus -v Harness "$image"
hfsplus "$image" addall "$1"
hfsplus "$image" symlink /Applications /Applications
dmg build "$image" "$2"
rm "$image"
