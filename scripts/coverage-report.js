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
  const measured = measuredFiles(after, changed);
  if (!measured.length) return "Coverage: none of the changed files holds code this command measures.\n";
  const rows = measured.map((file) => row(file, percents(before?.files[file], after.files[file])));
  return ["| File | Before | After | Change |", "|---|---|---|---|", ...rows, "", source(before, baseCommit), ""].join("\n");
}

/** A GitHub error that names the `changed` files whose coverage is lower than in `before`, by however little; empty when
 * there are none. A file `before` does not have cannot drop. */
export function drops(before, after, baseCommit, changed) {
  const dropped = measuredFiles(after, changed).filter((file) => before?.files[file] && coverageDifference(before.files[file], after.files[file]) < 0);
  if (!dropped.length) return "";
  const lines = dropped.map((file) => {
    const shown = percents(before.files[file], after.files[file]);
    return `${file}: ${shown.before}% before, ${shown.after}% after`;
  });
  const message = ["Coverage fell in these changed files:", ...lines, source(before, baseCommit)].join("\n");
  return `::error title=Coverage fell::${message.replaceAll("%", "%25").replaceAll("\n", "%0A")}\n`;
}

function measuredFiles(coverage, files) {
  return files.filter((file) => coverage.files[file]?.lines);
}

function row(file, { before, after, decimals }) {
  return `| \`${file}\` | ${before === null ? "—" : `${before}%`} | ${after}% | ${before === null ? "—" : change(after - before, decimals)} |`;
}

/** Below 0 when the share of covered lines fell, however little, and 0 when it stayed the same or `before` has no lines. */
function coverageDifference(before, after) {
  return after.covered * before.lines - before.covered * after.lines;
}

/** The percentages to show, `before` null for a file without one: with one decimal, or as many as it takes to tell them
 * apart when the coverage changed. */
function percents(before, after) {
  if (!before?.lines) return { before: null, after: percent(after, 1) };
  let decimals = 1;
  while (coverageDifference(before, after) !== 0 && percent(before, decimals) === percent(after, decimals)) decimals++;
  return { before: percent(before, decimals), after: percent(after, decimals), decimals };
}

/** Rounded down, so only a file with every line covered has 100%. */
function percent({ covered, lines }, decimals) {
  return Math.floor((covered * 100 * 10 ** decimals) / lines) / 10 ** decimals;
}

function change(points, decimals) {
  const size = Number(Math.abs(points).toFixed(decimals));
  if (size === 0) return "=";
  return `${Math.sign(points) === 1 ? "+" : "−"}${size}%`;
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
