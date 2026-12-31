import { type ReactNode } from "react";
import { type View, type Worker, workOn } from "../util";
import { type FolderPr, prKey } from "./folderPr";
import { type GroupedPr } from "./groupPrs";
import { type Verdicts } from "./types";
import { PrMark, prStatus } from "./PrMark";
import { PrBadges } from "./PrBadges";
import { type ArrangedPrs } from "./arrangePrs";
import { PrListHeading } from "./PrListHeading";
import { PrName } from "./PrName";
import { PrOverlap } from "./PrOverlap";
import { PrRow } from "./PrRow";
import { RemoveButton } from "./RemoveButton";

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

export function PrList({ rows, arranged, label, isOpen, rowKey, onView, onWorker, workers, verdicts, below, agentIcons, isExpanded = () => false, under, removable, children }: PrListProps) {
  const blocks = blockOf(rows, isExpanded);
  const statusOf = (p: FolderPr) => {
    const status = prStatus(p, workOn(workers, p.headRefName));
    return !agentIcons && status?.agent && under.get(prKey(p))?.some((w) => w.id === status.agent?.item) ? null : status;
  };
  const renderRow = ({ pr: p, depth, repoPlace }: GroupedPr<FolderPr>, i: number) => [
    <PrRow
      key={prKey(p)}
      p={p}
      depth={depth}
      blockClass={[blocks[i].underExpanded && "in-block", blocks[i].ends && !isExpanded(p) && "block-end"].filter(Boolean).join(" ")}
      current={isOpen(p)}
      status={statusOf(p)}
      onOpen={() => onView({ session: rowKey, pr: p.number, cwd: p.cwd })}
      onOpenAgent={(item) => onWorker?.(item)}
      remove={removable && <RemoveButton label={`Close #${p.number}`} />}
      agentIcons={agentIcons?.(p)}
    >
      <PrMark p={p} ready={arranged.ready(p)} agents={workOn(workers, p.headRefName)} />
      <span className="pr-names">
        <PrName name={repoPlace === "name" ? label(p.cwd) : p.headRefName} />
        {repoPlace === "underName" && <span className="pr-repository" title={label(p.cwd)}>{label(p.cwd)}</span>}
      </span>
      <PrBadges p={p} workers={workers} verdicts={verdicts} />
    </PrRow>,
    below(p, depth, blocks[i].inBlock && !blocks[i].ends ? "in-block" : ""),
  ];
  return (
    <ul>
      {rows.flatMap((row, i) => {
        const { heading, overlap } = row;
        const startsGroup = heading !== undefined && heading !== rows[i - 1]?.heading;
        const startsOverlap = overlap !== undefined && rows.findIndex((r) => r.overlap === overlap) === i;
        return [
          startsGroup && <PrListHeading key={`heading:${heading}`} text={heading} count={rows.filter((r) => r.heading === heading).length} />,
          startsOverlap && (
            <PrOverlap key={`overlap:${prKey(row.pr)}`} overlap={overlap}>
              {rows.flatMap((r, j) => (r.overlap === overlap ? renderRow(r, j) : []))}
            </PrOverlap>
          ),
          ...(overlap ? [] : renderRow(row, i)),
        ];
      })}
      {children}
    </ul>
  );
}
