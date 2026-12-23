# What a Linux build of the Mac app takes from a Mac

Releases are built on Linux. Two things cannot be made there, so they are made on a Mac and committed here:

- `libharness_swift.a`: the Swift code in `../swift/`, compiled.
- `stubs/`: for each of Apple's libraries, the names the app uses from it, which is all a linker needs to know.

Remake both with `scripts/mac-release/remake-mac-built.sh` on a Mac after changing `../swift/`, or when the Linux build
reports an undefined symbol or a missing framework. Pull requests run the Linux build, so they show when it is needed.
