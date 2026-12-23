#!/bin/sh
# One hash of everything compiled into mac-built/libharness_swift.a, to notice when it is out of date.
cd "$(dirname "$0")/../.." && cat src-tauri/swift/*.swift scripts/mac-release/compile-swift.sh | python3 -c 'import hashlib, sys; print(hashlib.sha256(sys.stdin.buffer.read()).hexdigest())'
