"""Writes linker stubs (.tbd) holding the names the released app takes from each Apple library, read from that app."""
import re, subprocess, sys, collections, pathlib

app, out = sys.argv[1], pathlib.Path(sys.argv[2])
run = lambda *cmd: subprocess.run(cmd, capture_output=True, text=True, check=True).stdout

install_names = {}
for line in run("otool", "-L", app).splitlines()[1:]:
    path = line.split()[0]
    install_names[re.sub(r"(\.[A-Z])?\.dylib$", "", path.rsplit("/", 1)[-1])] = path

symbols = collections.defaultdict(set)
for line in run("nm", "-m", "-u", app).splitlines():
    found = re.search(r"external (\S+) \(from ([^)]+)\)", line)
    if found:
        symbols[found[2]].add(found[1])

for name, path in install_names.items():
    if name == "libSystem":
        continue  # Zig ships its own.
    classes = sorted(s[len("_OBJC_CLASS_$_"):] for s in symbols[name] if s.startswith("_OBJC_CLASS_$_"))
    classes = sorted(set(classes) | {s[len("_OBJC_METACLASS_$_"):] for s in symbols[name] if s.startswith("_OBJC_METACLASS_$_")})
    plain = sorted(s for s in symbols[name] if not re.match(r"_OBJC_(CLASS|METACLASS)_\$_", s))
    quoted = lambda names: ", ".join(f"'{n}'" for n in names)
    text = f"--- !tapi-tbd\ntbd-version: 4\ntargets: [ arm64-macos ]\ninstall-name: '{path}'\nexports:\n  - targets: [ arm64-macos ]\n    symbols: [ {quoted(plain)} ]\n    objc-classes: [ {quoted(classes)} ]\n...\n"
    if ".framework/" in path:
        file = out / "frameworks" / f"{name}.framework" / f"{name}.tbd"
    else:
        file = out / "lib" / f"{name}.tbd"
    file.parent.mkdir(parents=True, exist_ok=True)
    file.write_text(text)
    print(f"{name}: {len(plain)} names, {len(classes)} classes")
