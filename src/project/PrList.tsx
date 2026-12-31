import { type ReactNode } from "react";
import { type View, type Worker } from "../util";
import { type FolderPr, prKey } from "./folderPr";
import { type GroupedPr } from "./groupPrs";
import { type Verdicts } from "./types";
import { type ArrangedPrs } from "./arrangePrs";
import { PrListHeading } from "./PrListHeading";
import { PrOverlap } from "./PrOverlap";
import { type Overlap } from "./overlaps";
import { PrListRow } from "./PrListRow";

// For each row, whether it sits under an expanded ancestor and whether it ends the blue block of an expanded pull request
// (the block runs from the expanded row to its last descendant). Rows come ordered with their children after them.
export function blockOf(rows: { pr: FolderPr; depth: number }[], expanded: (p: FolderPr) => boolean) {
  const stack: { depth: number; root: number }[] = [];
  const roots = rows.map(({ pr, depth }, i) => {
    while (stack.length && stack[stack.length - 1].depth >= depth) stack.pop();
    const ancestorRoot = stack.length ? stack[stack.length - 1].root : -1;
    const root = ancestorRoot >= 0 ? ancestorRoot : expanded(pr) ? i : -1;
    stack.push({ depth, root });
    return { root, underExpanded: ancestorRoot >= 0 };
  });
  return roots.map(({ root, underExpanded }, i) => ({ underExpanded, inBlock: root >= 0, ends: root >= 0 && roots[i + 1]?.root !== root }));
}

type Block = ReturnType<typeof blockOf>[number];

const startsGroup = (rows: GroupedPr<FolderPr>[], i: number) => rows[i].heading !== undefined && rows[i].heading !== rows[i - 1]?.heading;

// A set's rows in one block, drawn at the first of them.
function renderOverlap(rows: GroupedPr<FolderPr>[], i: number, overlap: Overlap, renderRow: (row: GroupedPr<FolderPr>, i: number) => ReactNode) {
  if (rows.findIndex((r) => r.overlap === overlap) !== i) return null;
  return (
    <PrOverlap key={`overlap:${prKey(rows[i].pr)}`} overlap={overlap}>
      {rows.map((r, j) => r.overlap === overlap && renderRow(r, j))}
    </PrOverlap>
  );
}

type PrListProps = {
  rows: GroupedPr<FolderPr>[];
  arranged: ArrangedPrs;
  // A folder's repository name.
  label: (cwd: string) => string;
  isOpen: (p: FolderPr) => boolean;
  rowKey: string;
  onView: (v: View) => void;
  onWorker?: (id: number) => void;
  workers: Worker[];
  verdicts: Verdicts;
  // What follows a row; `blockClass` is the class that fits it into the blue block of an expanded pull request above it.
  below: (p: FolderPr, depth: number, blockClass: string) => ReactNode;
  // The Work group's button with the agents on a pull request, on its row.
  agentIcons?: (p: FolderPr) => ReactNode;
  // Whether a pull request shows its agents under it (the Work group).
  isExpanded?: (p: FolderPr) => boolean;
  // The agents shown under each pull request's row (by `prKey`); an agent there is not repeated in the row's status line.
  under: Map<string, Worker[]>;
  // Whether each row has a trash button, as in the Work group.
  removable?: boolean;
  children: ReactNode;
};

// What the rows need of the list.
export type PrListRowProps = { row: GroupedPr<FolderPr>; block: Block; list: Omit<PrListProps, "rows" | "children"> & Required<Pick<PrListProps, "isExpanded">> };

export function PrList({ rows, children, isExpanded = () => false, ...rest }: PrListProps) {
  const list = { ...rest, isExpanded };
  const blocks = blockOf(rows, isExpanded);
  const renderRow = (row: GroupedPr<FolderPr>, i: number) => <PrListRow key={prKey(row.pr)} row={row} block={blocks[i]} list={list} />;
  return (
    <ul>
      {rows.flatMap((row, i) => [
        startsGroup(rows, i) && <PrListHeading key={`heading:${row.heading}`} text={row.heading!} count={rows.filter((r) => r.heading === row.heading).length} />,
        row.overlap ? renderOverlap(rows, i, row.overlap, renderRow) : renderRow(row, i),
      ])}
      {children}
    </ul>
  );
}
