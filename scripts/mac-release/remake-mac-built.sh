#!/bin/sh
# Remakes src-tauri/mac-built/, what a Linux build of the Mac app needs from a Mac. Run on a Mac, then commit it.
set -eu
cd "$(dirname "$0")/../.."
target=aarch64-apple-darwin

(cd src-tauri && sh ../scripts/mac-release/compile-swift.sh mac-built/libharness_swift.a arm64-apple-macos13.0)
sh scripts/mac-release/swift-sources-hash.sh > src-tauri/mac-built/swift-sources.sha256

# The app as Linux links it, to read from it every name it takes from Apple's libraries.
npm run build
HARNESS_LINK_MAC_BUILT=1 cargo build --release --target "$target" -p harness --features tauri/custom-protocol
built=${CARGO_TARGET_DIR:-target}
python3 scripts/mac-release/write_stubs.py src-tauri/mac-built/stubs \
  "$built/$target/release/harness" "$built/harness-command/$target/release/harness-command"
