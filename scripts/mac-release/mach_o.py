"""The little of a 64-bit Mach-O file's header that assembling the app reads and writes."""

import collections
import struct
import sys

LC_LOAD_DYLIB = 0xC
LC_LOAD_WEAK_DYLIB = 0x80000018
LC_REEXPORT_DYLIB = 0x8000001F
LC_BUILD_VERSION = 0x32


def load_commands(data):
    """Each load command's kind, where it starts and how long it is."""
    magic, _, _, _, command_count = struct.unpack_from("<5I", data)
    if magic != 0xFEEDFACF:
        sys.exit("not a 64-bit Mach-O file")
    offset = 32
    for _ in range(command_count):
        command, size = struct.unpack_from("<2I", data, offset)
        yield command, offset, size
        offset += size


def check_each_library_is_linked_once(binary):
    """macOS refuses to start a program that lists a library twice; neither linking nor signing notices."""
    data = binary.read_bytes()
    libraries = collections.Counter()
    for command, offset, size in load_commands(data):
        if command in (LC_LOAD_DYLIB, LC_LOAD_WEAK_DYLIB, LC_REEXPORT_DYLIB):
            (name_offset,) = struct.unpack_from("<I", data, offset + 8)
            libraries[data[offset + name_offset : offset + size].split(b"\0")[0].decode()] += 1
    repeated = [library for library, count in libraries.items() if count > 1]
    if repeated:
        sys.exit(f"{binary.name} lists {', '.join(repeated)} twice")


def set_sdk_version(binary, major, minor):
    """Rewrites the SDK version in LC_BUILD_VERSION; signing comes after, so it covers this."""
    data = bytearray(binary.read_bytes())
    for command, offset, _ in load_commands(data):
        if command == LC_BUILD_VERSION:
            struct.pack_into("<I", data, offset + 16, major << 16 | minor << 8)
            binary.write_bytes(data)
            return
    sys.exit(f"{binary.name} has no LC_BUILD_VERSION")
