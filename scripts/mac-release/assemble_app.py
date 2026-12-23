"""Puts the built binaries into an unsigned Harness.app, laid out as Tauri's bundler does it on a Mac.

Usage: assemble_app.py <version> <folder to make Harness.app in>
"""

import json
import pathlib
import plistlib
import shutil
import struct
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
TAURI = ROOT / "src-tauri"
BUILT = ROOT / "target/aarch64-apple-darwin/release"
# The SDK the app says it was built with. macOS gives an app the current look of its windows only from 26 up, and zig
# records the older SDK it ships headers from.
MACOS_SDK = (26, 0)
LC_BUILD_VERSION = 0x32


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


def set_sdk_version(binary, major, minor):
    """Rewrites the SDK version in a 64-bit Mach-O file's LC_BUILD_VERSION; signing comes after, so it covers this."""
    data = bytearray(binary.read_bytes())
    magic, _, _, _, command_count = struct.unpack_from("<5I", data)
    assert magic == 0xFEEDFACF, f"{binary} is not a 64-bit Mach-O file"
    offset = 32
    for _ in range(command_count):
        command, size = struct.unpack_from("<2I", data, offset)
        if command == LC_BUILD_VERSION:
            struct.pack_into("<I", data, offset + 16, major << 16 | minor << 8)
            binary.write_bytes(data)
            return
        offset += size
    sys.exit(f"{binary} has no LC_BUILD_VERSION")


def main(version, folder):
    config = json.loads((TAURI / "tauri.conf.json").read_text())
    contents = folder / "Harness.app/Contents"
    (contents / "MacOS").mkdir(parents=True)
    (contents / "Resources").mkdir()
    for name in ("harness", "harness-command"):
        binary = contents / "MacOS" / name
        shutil.copy(BUILT / name if name == "harness" else ROOT / "target/harness-command/aarch64-apple-darwin/release" / name, binary)
        binary.chmod(0o755)
        set_sdk_version(binary, *MACOS_SDK)
    (contents / "Info.plist").write_bytes(plistlib.dumps(info_plist(config, version)))
    shutil.copy(TAURI / "icons/icon.icns", contents / "Resources/icon.icns")
    for source, destination in config["bundle"]["resources"].items():
        shutil.copytree(TAURI / source, contents / "Resources" / destination)


if __name__ == "__main__":
    main(sys.argv[1], pathlib.Path(sys.argv[2]))
