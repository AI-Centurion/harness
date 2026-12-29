import { execFileSync } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { coverageCommands, lcovRun } from "./coverage-commands.js";
import { coverageSection, withCoverageSection } from "./coverage-section.js";
import { coverage, givenResults } from "./coverage.js";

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
function stage() {
  const root = folder();
  const work = join(root, "work");
  const git = (...args) => execFileSync("git", ["-c", "user.name=T", "-c", "user.email=t@t", ...args], { cwd: work, stdio: "pipe" });
  mkdirSync(join(work, "node_modules/.bin"), { recursive: true });
  mkdirSync(join(work, "node_modules/@vitest/coverage-v8"), { recursive: true });
  mkdirSync(join(root, "bin"));
  const vitest = `#!/bin/sh\nfor a; do case "$a" in --coverage.reportsDirectory=*) out=\${a#*=};; esac; done\nmkdir -p "$out"\nif grep -q two a.ts; then hit=1; else hit=0; fi\nprintf 'SF:%s/a.ts\\nDA:1,1\\nDA:2,%s\\nend_of_record\\n' "$PWD" "$hit" > "$out/lcov.info"\n`;
  writeFileSync(join(work, "node_modules/.bin/vitest"), vitest);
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
