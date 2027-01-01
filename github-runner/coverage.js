// `harness-command coverage`: measures the coverage of the files the branch's pull request changed, before and after,
// and writes it into the pull request's description. On the Mac, harness-core/src/pull_request_coverage.rs runs it after starting
// on GitHub each command a workflow accepts; on a runner, github-runner/bin/harness-command runs it alone.
//   node coverage.js commands      prints the pull request and the coverage commands to run, as JSON:
//                                  {"pullRequest": 12, "commands": [{"command": ..., "kind": ...}], "reason": ...}
//   node coverage.js [--table <command> <file>]... [--not-measured <command> <reason>]...
//                                  measures each other command here and writes the section; the tables and reasons
//                                  given are those of commands run elsewhere
import { execFileSync, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { coverageCommands, lcovRun } from "./coverage-commands.js";
import { coverageSection, withCoverageSection } from "./coverage-section.js";
import { compare, measure } from "./coverage-table.js";

const run = (program, args, cwd) => execFileSync(program, args, { cwd, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"], maxBuffer: 64 << 20 }).trim();

/** The branch's pull request and what it changed; throws when it has none or this commit is not the one it holds. */
export function pullRequestChanges(root) {
  let pr;
  try {
    pr = JSON.parse(run("gh", ["pr", "view", "--json", "number,baseRefName,headRefOid"], root));
  } catch (error) {
    throw new Error(`This branch has no pull request, or gh could not find it: open one first (gh pr create --draft).\n${error.stderr ?? error.message}`.trim());
  }
  const head = run("git", ["rev-parse", "HEAD"], root);
  if (head !== pr.headRefOid) throw new Error(`Pull request #${pr.number} is at ${pr.headRefOid.slice(0, 8)}, not at this commit ${head.slice(0, 8)}: commit and push first.`);
  try {
    run("git", ["fetch", "-q", "origin", pr.baseRefName], root);
  } catch {
    // An offline fetch leaves the base as it was last fetched.
  }
  const base = run("git", ["merge-base", "HEAD", `origin/${pr.baseRefName}`], root);
  const changed = run("git", ["diff", "--name-only", base, "HEAD"], root).split("\n").filter(Boolean);
  return { number: pr.number, head, base, changed };
}

/** The table of `command` for the `changed` files, measured on `head` in `root` and on `base` in a copy of its files
 * in a temporary folder: a copy, not a git worktree, so the repository's .git is left alone. Throws with the reason when
 * it could not be measured. */
export function measureHere(command, root, { head, base, changed }) {
  const scratch = mkdtempSync(join(tmpdir(), "harness-coverage-"));
  try {
    const tree = join(scratch, "base");
    mkdirSync(tree);
    const copied = spawnSync("sh", ["-c", 'git archive -o "$2.tar" "$1" && tar -xf "$2.tar" -C "$2"', "sh", base, tree], { cwd: root, encoding: "utf8", stdio: ["ignore", "ignore", "pipe"] });
    if (copied.status !== 0) throw new Error(`the files of ${base.slice(0, 8)} could not be copied: ${oneLine(copied.stderr)}`);
    if (existsSync(join(root, "node_modules"))) symlinkSync(join(root, "node_modules"), join(tree, "node_modules"));
    const after = measureIn(command, root, head, join(scratch, "after"));
    const before = measureIn(command, tree, base, join(scratch, "before"), root);
    return compare(before, after, base, changed);
  } finally {
    rmSync(scratch, { recursive: true });
  }
}

/** `text`'s lines joined, to fit on one line of the section. */
const oneLine = (text) => text.trim().split("\n").map((line) => line.trim()).filter(Boolean).join(" / ");

/** The coverage `command` measures in `folder` at `commit`. Rust compiles into `root`'s target folder, so the base
 * commit compiles only what changed. */
function measureIn(command, folder, commit, output, root = folder) {
  const { shell, file } = lcovRun(command, folder, output);
  mkdirSync(output);
  process.stderr.write(`Measuring \`${command}\` at ${commit.slice(0, 8)}…\n`);
  const env = { ...process.env, CI: "1", npm_config_yes: "false", CARGO_TARGET_DIR: process.env.CARGO_TARGET_DIR || join(root, "target") };
  const ran = spawnSync("sh", ["-c", shell], { cwd: folder, env, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"], maxBuffer: 256 << 20 });
  if (ran.status !== 0 || !existsSync(file)) {
    const end = oneLine(`${ran.stdout}${ran.stderr}`.trim().split("\n").slice(-5).join("\n"));
    throw new Error(`it failed at ${commit.slice(0, 8)}${end ? `: ${end}` : "."}`);
  }
  // Coverage tools write real paths, and on macOS the temporary folder is behind a symlink.
  return measure(commit, [readFileSync(file, "utf8")], realpathSync(folder));
}

/** Puts `section` in pull request `number`'s description as it is now, and leaves the rest of it alone. */
export function writeSection(root, number, section) {
  const body = JSON.parse(run("gh", ["pr", "view", String(number), "--json", "body"], root)).body;
  const scratch = mkdtempSync(join(tmpdir(), "harness-coverage-body-"));
  try {
    writeFileSync(join(scratch, "body.md"), withCoverageSection(body, section));
    run("gh", ["pr", "edit", String(number), "--body-file", join(scratch, "body.md")], root);
  } finally {
    rmSync(scratch, { recursive: true });
  }
}

/** The table `command` gives here, or why it gave none. */
function measuredHere(command, root, changes) {
  try {
    return { table: measureHere(command, root, changes) };
  } catch (error) {
    return { reason: oneLine(error.message) };
  }
}

/** The tables and reasons given on the command line, by command. */
export function givenResults(args) {
  const results = new Map();
  for (let i = 0; i < args.length; i += 3) {
    const [flag, command, value] = args.slice(i, i + 3);
    if (!["--table", "--not-measured"].includes(flag) || value === undefined) throw new Error("Usage: harness-command coverage");
    results.set(command, flag === "--table" ? { table: readFileSync(value, "utf8") } : { reason: value });
  }
  return results;
}

/** What `harness-command coverage` with `args` prints. */
export function coverage(args, root = run("git", ["rev-parse", "--show-toplevel"], process.cwd())) {
  const changes = pullRequestChanges(root);
  const plan = coverageCommands(root, changes.changed);
  if (args[0] === "commands") return JSON.stringify({ pullRequest: changes.number, ...plan });
  const given = givenResults(args);
  const results = plan.commands.map(({ command }) => ({ command, ...(given.has(command) ? given.get(command) : measuredHere(command, root, changes)) }));
  const tables = results.filter((r) => r.table !== undefined).map(({ command, table }) => (table.trim().startsWith("|") ? table : `\`${command}\`: ${table.replace(/^Coverage: /, "")}`));
  const notMeasured = results.filter((r) => r.table === undefined);
  const section = coverageSection(tables, notMeasured, plan.reason);
  writeSection(root, changes.number, section);
  return `${section}\nWritten into the description of pull request #${changes.number}.`;
}

if (process.argv[1] && realpathSync(process.argv[1]) === import.meta.filename) {
  try {
    process.stdout.write(`${coverage(process.argv.slice(2))}\n`);
  } catch (error) {
    process.stderr.write(`${error.message}\n`);
    process.exitCode = 1;
  }
}
