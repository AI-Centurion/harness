#!/bin/sh
# Builds the Mac app's two binaries on Linux. Needs cargo-zigbuild and zig (.github/actions/mac-cross-tools) and a built
# page (npm run build). Set TAURI_CONFIG to give the app a version.
set -eu
cd "$(dirname "$0")/../.."
mac_built=$PWD/src-tauri/mac-built

if [ "$(sh scripts/mac-release/swift-sources-hash.sh)" != "$(cat "$mac_built/swift-sources.sha256")" ]; then
  echo "::error::src-tauri/swift changed. Run scripts/mac-release/remake-mac-built.sh on a Mac and commit src-tauri/mac-built."
  exit 1
fi

# Where to find the stubs; which of them to link is up to src-tauri/swift_library.rs, so harness-command links none of them.
export CARGO_TARGET_AARCH64_APPLE_DARWIN_RUSTFLAGS="-L framework=$mac_built/stubs/frameworks -L native=$mac_built/stubs/lib"
export CFLAGS_aarch64_apple_darwin=-DOPENSSL_NO_APPLE_CRYPTO_RANDOM
export MACOSX_DEPLOYMENT_TARGET=13.0

if ! cargo zigbuild --release --target aarch64-apple-darwin -p harness --features tauri/custom-protocol; then
  echo "::error::If the linker reports an undefined symbol or a missing framework, the code now calls something new of Apple's: run scripts/mac-release/remake-mac-built.sh on a Mac and commit src-tauri/mac-built."
  exit 1
fi
