// The coverage of each file in LCOV, and the table of how a branch changed it. Shared by the coverage workflows
// (scripts/coverage-report.js) and `harness-command coverage` (coverage.js), on a GitHub runner too, where only this
// folder of Harness is checked out.

/** The coverage in LCOV `texts`, measured on `commit` in folder `root`. A line in several texts is covered when one of
 * them ran it. */
export function measure(commit, texts, root) {
  const files = new Map();
  for (const record of texts.flatMap((text) => text.split("end_of_record"))) {
    const file = record.match(/^SF:(.*)$/m)?.[1].replace(`${root}/`, "");
    if (!file) continue;
    if (!files.has(file)) files.set(file, new Map());
    const lines = files.get(file);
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
