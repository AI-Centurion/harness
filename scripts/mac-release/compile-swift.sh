#!/bin/sh
# Compiles src-tauri/swift/ into a static library. Usage, from src-tauri/: compile-swift.sh <library> <target triple>
exec xcrun swiftc -parse-as-library -emit-library -static -O -swift-version 5 \
  -module-name HarnessSwift -target "$2" swift/*.swift -o "$1"
