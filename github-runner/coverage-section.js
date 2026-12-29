// The Coverage section of a pull request's description, and the description with it put in (`harness-command coverage`).

const HEADING = /^(#{1,6})[ \t]+(.*?)[ \t#]*$/;
const FENCE = /^ {0,3}(`{3,}|~{3,})/;

/** The section: one table of every file measured, then what each command said beside its rows, or that coverage was not
 * measured and why. `tables` are the tables compare() (coverage-table.js) wrote, one a command; `notMeasured` says why
 * for each command that gave none; `reason` why no command was run at all. */
export function coverageSection(tables, notMeasured, reason) {
  const lines = tables.flatMap((table) => table.split("\n"));
  const rows = lines.filter((line) => line.startsWith("| `"));
  const notes = [...new Set(lines.filter((line) => line.trim() && !line.startsWith("|")))];
  const reasons = notMeasured.map(({ command, reason: why }) => `\`${command}\` was not measured: ${why}`);
  const parts = ["## Coverage", ""];
  if (rows.length) parts.push("| File | Before | After | Change |", "|---|---|---|---|", ...rows, "");
  else if (!notes.length && !reasons.length) parts.push(`Coverage was not measured${reason ? `: ${reason}` : "."}`, "");
  for (const note of [...notes, ...reasons]) parts.push(note, "");
  return parts.join("\n").trimEnd() + "\n";
}

/** `body` with `section` in place of its Coverage section, from that heading to the next one of the same or a higher
 * level, or after its end when it has none. Every other byte stays as it was; headings in code blocks do not count. */
export function withCoverageSection(body, section) {
  const lines = body.split(/(?<=\n)/);
  const headings = headingsOutsideCode(lines);
  const start = headings.find((h) => h.title.toLowerCase() === "coverage");
  if (!start) return body.trim() ? `${body.replace(/\s+$/, "")}\n\n${section}` : section;
  const end = headings.find((h) => h.index > start.index && h.level <= start.level);
  const before = lines.slice(0, start.index).join("");
  if (!end) return before + section;
  return `${before}${section}\n${lines.slice(end.index).join("")}`;
}

/** The index, level and title of each Markdown heading among `lines` that is not inside a fenced code block. */
function headingsOutsideCode(lines) {
  const headings = [];
  let fence = null;
  lines.forEach((raw, index) => {
    const line = raw.replace(/\r?\n$/, "");
    const opening = line.match(FENCE)?.[1];
    if (fence) {
      // A fence is one character repeated, so a closing one of the same character and at least as long starts with it.
      if (opening?.startsWith(fence) && line.trim() === opening) fence = null;
      return;
    }
    if (opening) return void (fence = opening);
    const heading = line.match(HEADING);
    if (heading) headings.push({ index, level: heading[1].length, title: heading[2] });
  });
  return headings;
}
