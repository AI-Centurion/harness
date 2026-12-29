import { execFileSync, spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { coverageCommands, lcovRun } from "./coverage-commands.js";
import { coverageSection, withCoverageSection } from "./coverage-section.js";
import { coverage, givenResults, measureHere } from "./coverage.js";

const folder = () => mkdtempSync(join(tmpdir(), "harness-coverage-test-"));
const TABLE = "| File | Before | After | Change |\n|---|---|---|---|\n| `a.rs` | 50% | 75% | +25% |\n\nBefore is main at 01234567, where the branch starts.\n";
const SECTION = "## Coverage\n\nnew\n";

describe("the Coverage section", () => {
  it("joins the tables into one, with each command's notes and reasons below", () => {
    const ui = "| File | Before | After | Change |\n|---|---|---|---|\n| `a.ts` | — | 10% | — |\n\nBefore is main at 01234567, where the branch starts.\n";
    expect(coverageSection([TABLE, ui], [{ command: "npm test", reason: "it failed." }])).toBe(
      "## Coverage\n\n| File | Before | After | Change |\n|---|---|---|---|\n| `a.rs` | 50% | 75% | +25% |\n| `a.ts` | — | 10% | — |\n\nBefore is main at 01234567, where the branch starts.\n\n`npm test` was not measured: it failed.\n",
    );
  });

  it("says coverage was not measured and why when there is no table", () => {
    expect(coverageSection([], [], "no tool.")).toBe("## Coverage\n\nCoverage was not measured: no tool.\n");
    expect(coverageSection([], [])).toBe("## Coverage\n\nCoverage was not measured.\n");
    expect(coverageSection([], [{ command: "x", reason: "gone." }])).toBe("## Coverage\n\n`x` was not measured: gone.\n");
  });

  it("is added after the rest of a description that has none", () => {
    expect(withCoverageSection("What changed.\n\n", SECTION)).toBe(`What changed.\n\n${SECTION}`);
    expect(withCoverageSection("", SECTION)).toBe(SECTION);
  });

  it("replaces the old one up to the next heading of the same or a higher level, and leaves every other byte", () => {
    const body = "Intro\r\n\r\n## Coverage\r\n\r\nold\r\n### Detail\r\nold too\r\n## Question for Ada\r\n\r\nWhich?\r\n";
    expect(withCoverageSection(body, SECTION)).toBe(`Intro\r\n\r\n${SECTION}\n## Question for Ada\r\n\r\nWhich?\r\n`);
    expect(withCoverageSection("A\n# Coverage\nold\n## Sub\nold\n", SECTION)).toBe(`A\n${SECTION}`);
  });

  it("ignores headings inside code blocks", () => {
    const body = "```md\n## Coverage\n```\n~~~\n## Not a heading\n~~~\n";
    expect(withCoverageSection(body, SECTION)).toBe(`${body.trimEnd()}\n\n${SECTION}`);
    expect(withCoverageSection("  ```\n## Coverage\n```\n## Coverage\nold\n", SECTION)).toBe(`  \`\`\`\n## Coverage\n\`\`\`\n${SECTION}`);
    const inside = "## Coverage\nold\n````\n## Fenced\n```\n````\n## Next\n";
    expect(withCoverageSection(inside, SECTION)).toBe(`${SECTION}\n## Next\n`);
  });
});

describe("the coverage commands", () => {
  it("are those CLAUDE.md names, or cargo llvm-cov and the coverage script, each when its kind of file changed", () => {
    const root = folder();
    writeFileSync(join(root, "Cargo.toml"), "");
    writeFileSync(join(root, "package.json"), JSON.stringify({ scripts: { coverage: "vitest run --coverage" } }));
    expect(coverageCommands(root, ["src/a.rs", "README.md"])).toEqual({ commands: [{ command: "cargo llvm-cov --workspace", kind: "rust" }], reason: null });
    expect(coverageCommands(root, ["src/a.tsx"]).commands).toEqual([{ command: "npm run coverage", kind: "ui" }]);
    expect(coverageCommands(root, ["README.md"]).reason).toBe("no changed file is Rust or JavaScript or TypeScript code, which `cargo llvm-cov --workspace` and `npm run coverage` measure.");
    writeFileSync(join(root, "CLAUDE.md"), "# Rules\nMeasure coverage with `cargo llvm-cov -p core`; never `npm install` anything.\nRun `npm test`.\n");
    expect(coverageCommands(root, ["a.rs", "b.ts"]).commands).toEqual([
      { command: "cargo llvm-cov -p core", kind: "rust" },
      { command: "npm run coverage", kind: "ui" },
    ]);
  });

  it("say why there are none in a project without a coverage tool", () => {
    expect(coverageCommands(folder(), ["a.rs"]).reason).toContain("the project has no coverage command");
    const scriptless = folder();
    writeFileSync(join(scriptless, "package.json"), "{}");
    writeFileSync(join(scriptless, "CLAUDE.md"), "No coverage here.\n");
    expect(coverageCommands(scriptless, ["a.ts"]).commands).toEqual([]);
  });

  it("take a UI command CLAUDE.md names in place of the coverage script", () => {
    const root = folder();
    writeFileSync(join(root, "package.json"), JSON.stringify({ scripts: { coverage: "vitest run --coverage" } }));
    writeFileSync(join(root, "CLAUDE.md"), "For coverage run `npx vitest run --coverage` or `npx vitest run --coverage`.\n");
    expect(coverageCommands(root, ["a.ts"]).commands).toEqual([{ command: "npx vitest run --coverage", kind: "ui" }]);
  });

  it("are given the flags that make Vitest or Jest write LCOV, and refused without the packages they need", () => {
    const root = folder();
    writeFileSync(join(root, "package.json"), JSON.stringify({ scripts: { coverage: "vitest run --coverage", jest: "jest" } }));
    expect(() => lcovRun("npm run coverage", root, "/out")).toThrow("node_modules is missing");
    mkdirSync(join(root, "node_modules/vitest"), { recursive: true });
    expect(() => lcovRun("npm run coverage", root, "/out")).toThrow("no @vitest/coverage-* package is installed");
    mkdirSync(join(root, "node_modules/@vitest/coverage-v8"), { recursive: true });
    expect(lcovRun("npm run coverage", root, "/out")).toEqual({
      shell: "npm run coverage -- --coverage.enabled --coverage.reporter=lcov --coverage.reportsDirectory='/out'",
      file: "/out/lcov.info",
    });
    expect(() => lcovRun("npm run jest", root, "/out")).toThrow("jest is not installed");
    mkdirSync(join(root, "node_modules/jest"));
    expect(lcovRun("npx jest", root, "/out").shell).toBe("npx jest --coverage --coverageReporters=lcov --coverageDirectory='/out'");
    expect(() => lcovRun("npx c8 node a.js", root, "/out")).toThrow("Harness does not know how to have it write LCOV");
    expect(() => lcovRun("npm run missing", root, "/out")).toThrow("Harness does not know how to have it write LCOV");
    expect(lcovRun("yarn run coverage", root, "/out").shell).toBe("yarn run coverage --coverage.enabled --coverage.reporter=lcov --coverage.reportsDirectory='/out'");
  });

  it("read the tables and reasons of commands run elsewhere", () => {
    const table = join(folder(), "t.md");
    writeFileSync(table, TABLE);
    expect(givenResults(["--table", "a", table, "--not-measured", "b", "why"])).toEqual(new Map([["a", { table: TABLE }], ["b", { reason: "why" }]]));
    expect(() => givenResults(["--table", "a"])).toThrow("Usage: harness-command coverage");
  });
});

// A repository whose branch covers one more line of a.ts, with a Vitest that writes LCOV from the file it finds, and a
// `gh` that keeps the description in body.md.
function stage({ failing = false } = {}) {
  const root = folder();
  const work = join(root, "work");
  const git = (...args) => execFileSync("git", ["-c", "user.name=T", "-c", "user.email=t@t", ...args], { cwd: work, stdio: "pipe" });
  mkdirSync(join(work, "node_modules/.bin"), { recursive: true });
  mkdirSync(join(work, "node_modules/@vitest/coverage-v8"), { recursive: true });
  mkdirSync(join(root, "bin"));
  const vitest = `#!/bin/sh\nfor a; do case "$a" in --coverage.reportsDirectory=*) out=\${a#*=};; esac; done\nmkdir -p "$out"\nif grep -q two a.ts; then hit=1; else hit=0; fi\nprintf 'SF:%s/a.ts\\nDA:1,1\\nDA:2,%s\\nend_of_record\\n' "$PWD" "$hit" > "$out/lcov.info"\n`;
  writeFileSync(join(work, "node_modules/.bin/vitest"), failing ? "#!/bin/sh\necho 1 test failed\nexit 1\n" : vitest);
  mkdirSync(join(work, "node_modules/vitest"));
  const gh = `#!/bin/sh\ncase "$*" in\n  "pr view --json number,baseRefName,headRefOid") printf '{"number":3,"baseRefName":"main","headRefOid":"%s"}' "$(git rev-parse HEAD)" ;;\n  "pr view 3 --json body") node -e 'process.stdout.write(JSON.stringify({ body: require("fs").readFileSync(process.argv[1], "utf8") }))' ${root}/body.md ;;\n  "pr edit 3 --body-file "*) cp "$5" ${root}/body.md ;;\n  *) exit 1 ;;\nesac\n`;
  writeFileSync(join(root, "bin/gh"), gh);
  for (const file of ["bin/gh", "work/node_modules/.bin/vitest"]) chmodSync(join(root, file), 0o755);
  execFileSync("git", ["init", "-q", "--bare", join(root, "github.git")]);
  execFileSync("git", ["init", "-q", "-b", "main", work]);
  writeFileSync(join(work, ".gitignore"), "node_modules\n");
  writeFileSync(join(work, "package.json"), JSON.stringify({ scripts: { coverage: "vitest run --coverage" } }));
  writeFileSync(join(work, "a.ts"), "one\n");
  git("add", ".");
  git("commit", "-qm", "one");
  git("remote", "add", "origin", join(root, "github.git"));
  git("push", "-q", "origin", "main");
  git("switch", "-qc", "feature");
  writeFileSync(join(work, "a.ts"), "one\ntwo\n");
  git("commit", "-qam", "two");
  writeFileSync(join(root, "body.md"), "Fixes it.\n\n## Question for Ada\n\nWhich?\n");
  return { root, work, git };
}

/** Runs `test` with `folder` first on PATH. */
function withPath(folder, test) {
  const path = process.env.PATH;
  process.env.PATH = `${folder}:${path}`;
  try {
    return test();
  } finally {
    process.env.PATH = path;
  }
}

/** A folder of stand-ins for programs, each a shell script by name. */
function programs(scripts) {
  const bin = folder();
  for (const [name, script] of Object.entries(scripts)) {
    writeFileSync(join(bin, name), `#!/bin/sh\n${script}\n`);
    chmodSync(join(bin, name), 0o755);
  }
  return bin;
}

describe("harness-command coverage", () => {
  it("measures the branch and its base here, writes the table into the description, and leaves the repository as it was", () => {
    const { root, work, git } = stage();
    const path = process.env.PATH;
    process.env.PATH = `${join(root, "bin")}:${path}`;
    try {
      coverage([], work);
      const body = readFileSync(join(root, "body.md"), "utf8");
      expect(body).toMatch(/^Fixes it\.\n\n## Question for Ada\n\nWhich\?\n\n## Coverage\n\n\| File \| Before \| After \| Change \|\n\|---\|---\|---\|---\|\n\| `a\.ts` \| 50% \| 100% \| \+50% \|\n\nBefore is main at \w{8}, where the branch starts\.\n$/);
      writeFileSync(join(root, "table.md"), TABLE);
      coverage(["--table", "npm run coverage", join(root, "table.md")], work);
      expect(readFileSync(join(root, "body.md"), "utf8")).toBe(`Fixes it.\n\n## Question for Ada\n\nWhich?\n\n${coverageSection([TABLE], [])}`);
      expect(git("worktree", "list").toString().trim().split("\n")).toHaveLength(1);
      expect(git("status", "--porcelain").toString()).toBe("");
      expect(existsSync(join(work, "coverage"))).toBe(false);
    } finally {
      process.env.PATH = path;
    }
  });
});

describe("harness-command coverage, when something is missing or fails", () => {
  it("gives the commands and the pull request's number", () => {
    const { root, work } = stage();
    const plan = withPath(join(root, "bin"), () => JSON.parse(coverage(["commands"], work)));
    expect(plan).toEqual({ pullRequest: 3, commands: [{ command: "npm run coverage", kind: "ui" }], reason: null });
  });

  it("names the command beside a table that holds no file", () => {
    const { root, work } = stage();
    writeFileSync(join(root, "none.md"), "Coverage: none of the changed files holds code this command measures.\n");
    withPath(join(root, "bin"), () => coverage(["--table", "npm run coverage", join(root, "none.md")], work));
    expect(readFileSync(join(root, "body.md"), "utf8")).toContain("## Coverage\n\n`npm run coverage`: none of the changed files holds code this command measures.\n");
  });

  it("says why a command that fails was not measured, on one line", () => {
    const { root, work } = stage({ failing: true });
    withPath(join(root, "bin"), () => coverage([], work));
    expect(readFileSync(join(root, "body.md"), "utf8")).toMatch(/## Coverage\n\n`npm run coverage` was not measured: it failed at \w{8}: .*1 test failed\n$/);
  });

  it("refuses a branch without a pull request, a missing gh, and a commit the pull request does not hold", () => {
    const { work, git } = stage();
    expect(() => withPath(programs({ gh: "echo 'no pull requests found' >&2; exit 1" }), () => coverage([], work))).toThrow(
      "This branch has no pull request, or gh could not find it: open one first (gh pr create --draft).\nno pull requests found",
    );
    const path = process.env.PATH;
    process.env.PATH = folder();
    try {
      expect(() => coverage([], work)).toThrow(/This branch has no pull request, or gh could not find it: open one first \(gh pr create --draft\)\.\n.*ENOENT/);
    } finally {
      process.env.PATH = path;
    }
    expect(() => withPath(programs({ gh: "exit 1" }), () => coverage([], work))).toThrow(/^This branch has no pull request, or gh could not find it: open one first \(gh pr create --draft\)\.$/);
    const old = git("rev-parse", "HEAD~1").toString().trim();
    const head = git("rev-parse", "HEAD").toString().trim();
    const gh = `printf '{"number":3,"baseRefName":"main","headRefOid":"${old}"}'`;
    expect(() => withPath(programs({ gh }), () => coverage([], work))).toThrow(`Pull request #3 is at ${old.slice(0, 8)}, not at this commit ${head.slice(0, 8)}: commit and push first.`);
  });

  it("runs as a program: prints the section, or the error and exits 1", () => {
    const { root, work } = stage();
    const env = { ...process.env, PATH: `${join(root, "bin")}:${process.env.PATH}` };
    const printed = execFileSync("node", [join(import.meta.dirname, "coverage.js")], { cwd: work, env, encoding: "utf8" });
    expect(printed).toMatch(/^## Coverage\n[^]*Written into the description of pull request #3\.\n$/);
    const refused = spawnSync("node", [join(import.meta.dirname, "coverage.js"), "--table"], { cwd: work, env, encoding: "utf8" });
    expect({ status: refused.status, stderr: refused.stderr }).toEqual({ status: 1, stderr: "Usage: harness-command coverage\n" });
  });
});

describe("measuring Rust here", () => {
  // A Cargo project whose `cargo` writes LCOV for a.rs, covering line 2 only once a.rs says two.
  function cargoProject(cargo) {
    const root = folder();
    const git = (...args) => execFileSync("git", ["-c", "user.name=T", "-c", "user.email=t@t", ...args], { cwd: root, stdio: "pipe" }).toString().trim();
    git("init", "-q");
    writeFileSync(join(root, "a.rs"), "one\n");
    git("add", ".");
    git("commit", "-qm", "one");
    const base = git("rev-parse", "HEAD");
    writeFileSync(join(root, "a.rs"), "one\ntwo\n");
    git("commit", "-qam", "two");
    const bin = programs({ cargo, rustup: "echo llvm-tools-x86_64-unknown-linux-gnu" });
    return { root, bin, changes: { head: git("rev-parse", "HEAD"), base, changed: ["a.rs"] } };
  }
  const WRITES_LCOV = `[ "$2" = --version ] && exit 0
for a; do [ "$prev" = --output-path ] && out=$a; prev=$a; done
if grep -q two a.rs; then hit=1; else hit=0; fi
printf 'SF:%s/a.rs\\nDA:1,1\\nDA:2,%s\\nend_of_record\\n' "$PWD" "$hit" > "$out"`;

  it("measures the branch and its base with cargo llvm-cov writing LCOV, both compiling into the branch's target", () => {
    const { root, bin, changes } = cargoProject(`[ "$2" = --version ] && exit 0\necho "$CARGO_TARGET_DIR" >> "${"$"}HOME/target-dirs"\n${WRITES_LCOV}`);
    const home = folder();
    const [path, homeBefore, targetBefore] = [process.env.PATH, process.env.HOME, process.env.CARGO_TARGET_DIR];
    const progress = [];
    const write = process.stderr.write;
    Object.assign(process.env, { PATH: `${bin}:${path}`, HOME: home, CARGO_TARGET_DIR: "" });
    process.stderr.write = (text) => progress.push(text);
    try {
      expect(measureHere("cargo llvm-cov --workspace", root, changes)).toContain("| `a.rs` | 50% | 100% | +50% |");
      process.env.CARGO_TARGET_DIR = "/elsewhere";
      measureHere("cargo llvm-cov --workspace", root, changes);
    } finally {
      process.stderr.write = write;
      Object.assign(process.env, { PATH: path, HOME: homeBefore });
      if (targetBefore === undefined) delete process.env.CARGO_TARGET_DIR;
      else process.env.CARGO_TARGET_DIR = targetBefore;
    }
    const target = join(root, "target");
    expect(readFileSync(join(home, "target-dirs"), "utf8")).toBe(`${target}\n${target}\n/elsewhere\n/elsewhere\n`);
    expect(progress.slice(0, 2)).toEqual([`Measuring \`cargo llvm-cov --workspace\` at ${changes.head.slice(0, 8)}…\n`, `Measuring \`cargo llvm-cov --workspace\` at ${changes.base.slice(0, 8)}…\n`]);
  });

  it("counts a run that writes no LCOV file as failed", () => {
    const { root, bin, changes } = cargoProject("exit 0");
    expect(() => withPath(bin, () => measureHere("cargo llvm-cov", root, changes))).toThrow(`it failed at ${changes.head.slice(0, 8)}.`);
  });

  it("says what a failed run printed last, or that it printed nothing", () => {
    const { root, bin, changes } = cargoProject('[ "$2" = --version ] && exit 0\necho compiling\necho error: it broke >&2\nexit 101');
    expect(() => withPath(bin, () => measureHere("cargo llvm-cov", root, changes))).toThrow(`it failed at ${changes.head.slice(0, 8)}: compiling / error: it broke`);
    const silent = cargoProject('[ "$2" = --version ] && exit 0\nexit 1');
    expect(() => withPath(silent.bin, () => measureHere("cargo llvm-cov", silent.root, silent.changes))).toThrow(`it failed at ${silent.changes.head.slice(0, 8)}.`);
  });

  it("says when the base commit's files could not be copied", () => {
    const { root, bin, changes } = cargoProject(WRITES_LCOV);
    expect(() => withPath(bin, () => measureHere("cargo llvm-cov", root, { ...changes, base: "f".repeat(40) }))).toThrow(/^the files of ffffffff could not be copied: fatal: /);
  });

  it("refuses to run without cargo-llvm-cov or llvm-tools, and runs where rustup is not there to ask", () => {
    const out = "/out";
    expect(() => withPath(programs({ cargo: "exit 101" }), () => lcovRun("cargo llvm-cov", folder(), out))).toThrow("cargo-llvm-cov is not installed here, and Harness installs no tool.");
    expect(() => withPath(programs({ cargo: "exit 0", rustup: "echo rust-src" }), () => lcovRun("cargo llvm-cov", folder(), out))).toThrow("the Rust component llvm-tools is not installed here");
    expect(withPath(programs({ cargo: "exit 0", rustup: "exit 1" }), () => lcovRun("cargo llvm-cov -p a", folder(), out))).toEqual({ shell: "cargo llvm-cov -p a --lcov --output-path '/out/lcov.info'", file: "/out/lcov.info" });
  });
});
