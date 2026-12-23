"""Puts the built binaries into an unsigned Harness.app, laid out as Tauri's bundler does it on a Mac.

Usage: assemble_app.py <version> <folder to make Harness.app in>
"""

import json
import pathlib
import plistlib
import shutil
import sys

from mach_o import check_each_library_is_linked_once, set_sdk_version

ROOT = pathlib.Path(__file__).resolve().parents[2]
TAURI = ROOT / "src-tauri"
# Where build-on-linux.sh leaves each of the app's two programs; harness-command has a target folder of its own.
BUILT_PROGRAMS = (
    ROOT / "target/aarch64-apple-darwin/release/harness",
    ROOT / "target/harness-command/aarch64-apple-darwin/release/harness-command",
)
# The SDK the app says it was built with. macOS gives an app the current look of its windows only from 26 up, and zig
# records the older SDK it ships headers from.
MACOS_SDK = (26, 0)


def info_plist(config, version):
    name, bundle = config["productName"], config["bundle"]
    return {
        "CFBundleDevelopmentRegion": "English",
        "CFBundleDisplayName": name,
        "CFBundleExecutable": "harness",
        "CFBundleIconFile": "icon.icns",
        "CFBundleIdentifier": config["identifier"],
        "CFBundleInfoDictionaryVersion": "6.0",
        "CFBundleName": name,
        "CFBundlePackageType": "APPL",
        "CFBundleShortVersionString": version,
        "CFBundleVersion": version,
        "CSResourcesFileMapped": True,
        "LSMinimumSystemVersion": bundle["macOS"]["minimumSystemVersion"],
        "LSRequiresCarbon": True,
        "NSHighResolutionCapable": True,
        # The reasons macOS shows when it asks for the microphone and speech recognition.
        **plistlib.loads((TAURI / "Info.plist").read_bytes()),
    }


def main(version, folder):
    config = json.loads((TAURI / "tauri.conf.json").read_text())
    contents = folder / "Harness.app/Contents"
    (contents / "MacOS").mkdir(parents=True)
    (contents / "Resources").mkdir()
    for built in BUILT_PROGRAMS:
        binary = contents / "MacOS" / built.name
        shutil.copy(built, binary)
        binary.chmod(0o755)
        check_each_library_is_linked_once(binary)
        set_sdk_version(binary, *MACOS_SDK)
    (contents / "Info.plist").write_bytes(plistlib.dumps(info_plist(config, version)))
    shutil.copy(TAURI / "icons/icon.icns", contents / "Resources/icon.icns")
    for source, destination in config["bundle"]["resources"].items():
        shutil.copytree(TAURI / source, contents / "Resources" / destination)


if __name__ == "__main__":
    main(sys.argv[1], pathlib.Path(sys.argv[2]))
