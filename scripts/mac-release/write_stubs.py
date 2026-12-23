"""Writes linker stubs (.tbd): for each Apple library, the names the given Mac binaries take from it.

Usage, on a Mac: write_stubs.py <stubs folder> <binary>...
"""

import collections
import pathlib
import re
import shutil
import subprocess
import sys

# Zig and cargo-zigbuild bring stubs for these; a second one would link the library twice.
SHIPPED_BY_THE_LINUX_LINKER = {"libSystem", "libiconv.2", "libcharset.1"}
OBJC_CLASS = re.compile(r"_OBJC_(?:CLASS|METACLASS)_\$_(.+)")


def output_of(*command):
    return subprocess.run(command, capture_output=True, text=True, check=True).stdout


def install_names_of(binary):
    """Each linked library's name (AppKit, libobjc.A without its version letter) and where macOS keeps it."""
    paths = (line.split()[0] for line in output_of("otool", "-L", binary).splitlines()[1:])
    return {re.sub(r"(\.[A-Z])?\.dylib$", "", path.rsplit("/", 1)[-1]): path for path in paths}


def imported_symbols_of(binary):
    for line in output_of("nm", "-m", "-u", binary).splitlines():
        found = re.search(r"external (\S+) \(from ([^)]+)\)", line)
        if found:
            yield found[2], found[1]


def stub(install_name, symbols):
    classes = sorted({match[1] for s in symbols if (match := OBJC_CLASS.fullmatch(s))})
    plain = sorted(s for s in symbols if not OBJC_CLASS.fullmatch(s))
    # Zig's parser refuses a comma after a list's last entry.
    quoted = lambda names: ",\n      ".join(f"'{name}'" for name in names)
    return (
        "--- !tapi-tbd\ntbd-version: 4\ntargets: [ arm64-macos ]\n"
        f"install-name: '{install_name}'\n"
        "exports:\n  - targets: [ arm64-macos ]\n"
        f"    symbols: [ {quoted(plain)} ]\n"
        f"    objc-classes: [ {quoted(classes)} ]\n...\n"
    )


def main(folder, binaries):
    install_names, symbols = {}, collections.defaultdict(set)
    for binary in binaries:
        install_names.update(install_names_of(binary))
        for library, symbol in imported_symbols_of(binary):
            symbols[library].add(symbol)
    shutil.rmtree(folder, ignore_errors=True)
    for library, install_name in sorted(install_names.items()):
        if library in SHIPPED_BY_THE_LINUX_LINKER:
            continue
        if ".framework/" in install_name:
            file = folder / "frameworks" / f"{library}.framework" / f"{library}.tbd"
        else:
            file = folder / "lib" / f"{library}.tbd"
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(stub(install_name, symbols[library]))


if __name__ == "__main__":
    main(pathlib.Path(sys.argv[1]), sys.argv[2:])
