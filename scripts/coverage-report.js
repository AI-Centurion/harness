// The coverage of each file, and how a branch changed it (.github/actions/coverage-report):
//   node scripts/coverage-report.js measure <commit> <LCOV file>...            prints the coverage as JSON
//   node scripts/coverage-report.js compare <before.json> <after.json> <base commit> < changed files, one a line
//                                                                              prints a table in Markdown
//   node scripts/coverage-report.js drops <before.json> <after.json> <base commit> < changed files, one a line
//                                                                              prints a GitHub error that names the files
//                                                                              whose coverage fell, and exits 1; prints
//                                                                              nothing when none did
// The JSON is {"commit": "<hash>", "files": {"src/a.ts": {"covered": 3, "lines": 4}}}.
import { existsSync, readFileSync } from "node:fs";
import { compare, drops, measure } from "../github-runner/coverage-table.js";

export { compare, drops, measure };

/** What the command with these arguments prints, reading its standard `input` when it needs it. */
export function run([command, ...args], input) {
  if (command === "measure") {
    const [commit, ...lcovFiles] = args;
    if (!lcovFiles.length) throw new Error("No LCOV file was given.");
    return JSON.stringify(measure(commit, lcovFiles.map((file) => readFileSync(file, "utf8")), process.cwd()));
  }
  const [before, after, baseCommit] = args;
  const read = (file) => JSON.parse(readFileSync(file, "utf8"));
  const report = command === "drops" ? drops : compare;
  return report(existsSync(before) ? read(before) : null, read(after), baseCommit, input().split("\n"));
}

/** Runs the command `process` was started with. */
export function main(process, input) {
  const args = process.argv.slice(2);
  const output = run(args, input);
  process.stdout.write(output);
  if (args[0] === "drops" && output) process.exitCode = 1;
}

if (import.meta.main) main(process, () => readFileSync(0, "utf8"));
