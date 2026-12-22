// The coverage of each file, and how a branch changed it (.github/actions/coverage-report):
//   node scripts/coverage-report.js measure <commit> <LCOV file>...            prints the coverage as JSON
//   node scripts/coverage-report.js compare <before.json> <after.json> <base commit> < changed files, one a line
//                                                                              prints a table in Markdown
// The JSON is {"commit": "<hash>", "files": {"src/a.ts": {"covered": 3, "lines": 4}}}.
import { existsSync, readFileSync } from "node:fs";

/** The coverage in LCOV `texts`, measured on `commit` in folder `root`. A line in several texts is covered when one of
 * them ran it. */
export function measure(commit, texts, root) {
  const files = new Map();
  for (const record of texts.flatMap((text) => text.split("end_of_record"))) {
    const file = record.match(/^SF:(.*)$/m)?.[1].replace(`${root}/`, "");
    if (!file) continue;
    const lines = files.get(file) ?? new Map();
    files.set(file, lines);
    for (const [, line, count] of record.matchAll(/^DA:(\d+),(\d+)/gm)) lines.set(line, lines.get(line) || Number(count) > 0);
  }
  const counts = [...files].map(([file, lines]) => [file, { covered: [...lines.values()].filter(Boolean).length, lines: lines.size }]);
  return { commit, files: Object.fromEntries(counts) };
}

/** The table of the `changed` files that hold measured code. `before` is main's coverage, null when there is none, and
 * `baseCommit` the commit of main the branch starts from. */
export function compare(before, after, baseCommit, changed) {
  const measured = changed.filter((file) => after.files[file]?.lines);
  if (!measured.length) return "Coverage: none of the changed files holds code this command measures.\n";
  const rows = measured.map((file) => row(file, percent(before?.files[file]), percent(after.files[file])));
  return ["| File | Before | After | Change |", "|---|---|---|---|", ...rows, "", source(before, baseCommit), ""].join("\n");
}

function row(file, before, after) {
  return `| \`${file}\` | ${before === null ? "—" : `${before}%`} | ${after}% | ${before === null ? "—" : change(after - before)} |`;
}

/** Rounded down, so only a file with every line covered has 100%. */
function percent(count) {
  return count?.lines ? Math.floor((count.covered / count.lines) * 1000) / 10 : null;
}

function change(points) {
  const size = Number(Math.abs(points).toFixed(1));
  if (size === 0) return "=";
  return `${points > 0 ? "+" : "−"}${size}%`;
}

function source(before, baseCommit) {
  const base = baseCommit.slice(0, 8);
  if (!before) return `Main has no coverage saved, so Before is empty for every file; the branch starts from ${base}.`;
  const measured = before.commit.slice(0, 8);
  if (measured === base) return `Before is main at ${base}, where the branch starts.`;
  return `Before is main at ${measured}: no coverage is saved for ${base}, where the branch starts, so other pull requests' changes may show.`;
}

/** What the command with these arguments prints, reading its standard `input` when it needs it. */
export function run([command, ...args], input) {
  if (command === "measure") {
    const [commit, ...lcovFiles] = args;
    if (!lcovFiles.length) throw new Error("No LCOV file was given.");
    return JSON.stringify(measure(commit, lcovFiles.map((file) => readFileSync(file, "utf8")), process.cwd()));
  }
  const [before, after, baseCommit] = args;
  const read = (file) => JSON.parse(readFileSync(file, "utf8"));
  return compare(existsSync(before) ? read(before) : null, read(after), baseCommit, input().split("\n"));
}

if (import.meta.main) process.stdout.write(run(process.argv.slice(2), () => readFileSync(0, "utf8")));
