import { useMemo, useState } from "react";

// One row of the two columns (prompt_diff.rs `DiffRow`): the line before trimming, the line after it, and where the
// line after came from. "changed" is a cut line beside an added one.
export type DiffRow = { kind: "same" | "cut" | "added" | "changed"; before?: string; after?: string; source?: string };
export type PromptDiff = { beforeCharacters: number; afterCharacters: number; rows: DiffRow[] };

// Rows drawn as one block, which the browser skips laying out while it is off screen, so a long prompt scrolls quickly.
const BLOCK_ROWS = 200;

// The whole first request before trimming on the left and after it on the right, lined up, cut lines coloured on the
// left and added ones on the right; each part of the right side starts with the name of where its text came from.
// A phone shows one side at a time, picked with the Before / After switch.
export function PromptColumns({ diff }: { diff: PromptDiff }) {
  const [side, setSide] = useState<"before" | "after">("after");
  const labels = useMemo(() => partLabels(diff.rows), [diff.rows]);
  const blocks = [];
  for (let at = 0; at < diff.rows.length; at += BLOCK_ROWS) blocks.push(at);
  return (
    <div className={`prompt-columns showing-${side}`}>
      <div className="prompt-sides" role="group" aria-label="Side shown">
        {(["before", "after"] as const).map((s) => (
          <button key={s} type="button" aria-pressed={side === s} onClick={() => setSide(s)}>
            {s === "before" ? "Before" : "After"}
          </button>
        ))}
      </div>
      <div className="prompt-row prompt-titles">
        <strong className="prompt-before">Before trimming</strong>
        <strong className="prompt-after">After trimming</strong>
      </div>
      {blocks.map((at) => (
        <div key={at} className="prompt-block">
          {diff.rows.slice(at, at + BLOCK_ROWS).map((row, i) => (
            <Row key={at + i} row={row} label={labels[at + i]} />
          ))}
        </div>
      ))}
    </div>
  );
}

function Row({ row, label }: { row: DiffRow; label: string | null }) {
  const cut = row.kind === "cut" || row.kind === "changed";
  const added = row.kind === "added" || row.kind === "changed";
  return (
    <div className="prompt-row">
      <div className={`prompt-before${cut ? " cut" : ""}${row.before === undefined ? " gap" : ""}`}>{row.before}</div>
      <div className={`prompt-after${added ? " added" : ""}${row.after === undefined ? " gap" : ""}`}>
        {label !== null && <span className="prompt-source">{label}</span>}
        {row.after}
      </div>
    </div>
  );
}

// The source to name at each row: its own where the part it starts differs from the one before it, else null.
function partLabels(rows: DiffRow[]): (string | null)[] {
  let last: string | undefined;
  return rows.map(({ source }) => {
    if (source === undefined || source === last) return null;
    last = source;
    return source;
  });
}
