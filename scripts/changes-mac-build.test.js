import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { afterEach, beforeEach, expect, test } from "vitest";

const SCRIPT = resolve("scripts/mac-release/changes-mac-build.sh");
const MAC_ONLY = '#[cfg(target_os = "macos")]\nfn beep() {}\n';
let repository;

const git = (...args) =>
  execFileSync("git", ["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", ...args], { cwd: repository, encoding: "utf8" }).trim();

/** Commits `files`, a path to its text or to null for a deleted file, and returns the commit. */
function commit(files) {
  for (const [path, text] of Object.entries(files)) {
    const file = join(repository, path);
    mkdirSync(dirname(file), { recursive: true });
    if (text === null) rmSync(file);
    else writeFileSync(file, text);
  }
  git("add", "-A");
  git("commit", "-qm", "change");
  return git("rev-parse", "HEAD");
}

/** The files that make the Mac app build when `before` becomes `after`. */
function changesMacBuild(before, after) {
  const base = commit({ "start.txt": "", ...before });
  const printed = execFileSync(SCRIPT, [base, commit(after)], { cwd: repository, encoding: "utf8" });
  return printed.split("\n").filter(Boolean);
}

beforeEach(() => {
  repository = mkdtempSync(join(tmpdir(), "changes-mac-build-"));
  git("init", "-q");
});
afterEach(() => rmSync(repository, { recursive: true }));

test("code and files that are the same on every system do not build the Mac app", () => {
  const files = ["harness-core/src/git.rs", "src/App.tsx", "prompts/commands.md", "README.md", ".github/workflows/release.yml", "scripts/build-relay.js"];
  expect(changesMacBuild({}, Object.fromEntries(files.map((file) => [file, "x"])))).toEqual([]);
});

test("a Rust file with Mac-only code builds it, also when the change adds, removes or deletes that code", () => {
  const before = { "a/kept.rs": MAC_ONLY, "a/removed.rs": MAC_ONLY, "a/deleted.rs": MAC_ONLY, "a/added.rs": "" };
  const after = { "a/kept.rs": `${MAC_ONLY}// more`, "a/removed.rs": "", "a/deleted.rs": null, "a/added.rs": MAC_ONLY };
  expect(changesMacBuild(before, after)).toEqual(["a/added.rs", "a/deleted.rs", "a/kept.rs", "a/removed.rs"]);
});

test("a Rust file called macos builds it, as the line that makes it Mac-only is in another file", () => {
  expect(changesMacBuild({}, { "a/macos.rs": "fn f() {}", "a/macos/b.rs": "fn g() {}" })).toEqual(["a/macos.rs", "a/macos/b.rs"]);
});

test("tests do not build it, even Mac-only ones", () => {
  expect(changesMacBuild({}, { "a/src/tests.rs": MAC_ONLY, "a/src/tests/b.rs": MAC_ONLY })).toEqual([]);
});

test("dependencies, the build and the files only a Mac uses build it", () => {
  const files = [
    ".github/actions/mac-cross-tools/action.yml",
    ".github/workflows/check.yml",
    "Cargo.lock",
    "scripts/mac-release/build-on-linux.sh",
    "src-tauri/build.rs",
    "src-tauri/mac-built/README.md",
    "src-tauri/swift/Dictation.swift",
    "src-tauri/tauri.conf.json",
  ];
  expect(changesMacBuild({}, Object.fromEntries(files.map((file) => [file, "x"])))).toEqual(files);
});
