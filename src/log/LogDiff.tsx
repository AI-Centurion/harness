import { DiffBody, type DiffLine } from "../diff";

// Claude Code's `structuredPatch` hunk; the fallback built from an Edit's arguments has no line numbers.
export type Hunk = { oldStart?: number; oldLines?: number; newStart?: number; newLines?: number; lines: string[] };

// shortcut: a diff in the log draws its first 200 lines only, so a Write of a big file cannot flood it.
const LOG_DIFF_LINES = 200;

export function LogDiff({ path, hunks }: { path: string; hunks: Hunk[] }) {
  const lines = hunks.flatMap((h) => {
    let o = h.oldStart;
    let n = h.newStart;
    const head: DiffLine[] = n === undefined ? [] : [{ kind: "hunk", text: `@@ -${o},${h.oldLines} +${n},${h.newLines} @@` }];
    return head.concat(
      h.lines.map((text): DiffLine => {
        const kind = text[0] === "+" ? "add" : text[0] === "-" ? "del" : "ctx";
        return {
          kind,
          text,
          old: o === undefined || kind === "add" ? undefined : o++,
          new: n === undefined || kind === "del" ? undefined : n++,
        };
      }),
    );
  });
  return (
    <div className="log-diff">
      <DiffBody f={{ path, lines: lines.slice(0, LOG_DIFF_LINES) }} />
      {lines.length > LOG_DIFF_LINES && <div className="log-diff-more">… {lines.length - LOG_DIFF_LINES} more lines</div>}
    </div>
  );
}
