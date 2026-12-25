import { type ReactNode } from "react";
import { type View, type Worker, workOn } from "../util";
import { type FolderPr, prKey } from "./folderPr";
import { type PrGrouping } from "./groupPrs";
import { type Verdicts } from "./types";
import { PrMark, prStatus } from "./PrMark";
import { PrBadges } from "./PrBadges";
import { type ArrangedPrs } from "./arrangePrs";
import { PrRow } from "./PrRow";
import { RemoveButton } from "./RemoveButton";

// A repo heading before a row whose repo differs from the row above it, and a grouping heading before a row whose repo
// or heading differs.
type Headed = { heading?: string; repo?: string };
const startsRepo = (rows: Headed[], i: number) => rows[i].repo !== undefined && (i === 0 || rows[i - 1].repo !== rows[i].repo);
const startsGroup = (rows: Headed[], i: number) =>
  rows[i].heading !== undefined && (i === 0 || rows[i - 1].heading !== rows[i].heading || rows[i - 1].repo !== rows[i].repo);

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
  rows: { pr: FolderPr; depth: number; heading?: string; repo?: string }[];
  arranged: ArrangedPrs;
  grouping: PrGrouping;
  pre: (cwd: string) => string;
  isOpen: (p: FolderPr) => boolean;
  relevant: (p: FolderPr) => boolean;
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

export function PrList({ rows, arranged, grouping, pre, isOpen, relevant, rowKey, onView, onWorker, workers, verdicts, below, agentIcons, isExpanded, under, removable, children }: PrListProps) {
  const blocks = blockOf(rows, (p) => isExpanded?.(p) ?? false);
  const statusOf = (p: FolderPr) => {
    const status = prStatus(p, workOn(workers, p.headRefName));
    return !agentIcons && status?.agent && under.get(prKey(p))?.some((w) => w.id === status.agent?.item) ? null : status;
  };
  return (
    <ul>
      {rows.flatMap(({ pr: p, depth, heading, repo }, i) => [
        ...(startsRepo(rows, i)
          ? [
              <li key={`repo:${repo}`} className="item pr-branch pr-repo" title={repo}>
                <span className="label">{repo}</span>
              </li>,
            ]
          : []),
        ...(startsGroup(rows, i)
          ? [
              <li key={`heading:${repo}/${heading}`} className={`item pr-branch${repo === undefined ? "" : " pr-group"}`} title={heading}>
                <span className="label">{heading}</span>
              </li>,
            ]
          : []),
        <PrRow
          key={prKey(p)}
          p={p}
          depth={depth}
          blockClass={[blocks[i].underExpanded && "in-block", blocks[i].ends && !isExpanded?.(p) && "block-end"].filter(Boolean).join(" ")}
          relevant={relevant(p)}
          current={isOpen(p)}
          status={statusOf(p)}
          ready={arranged.ready(p)}
          onOpen={() => onView({ session: rowKey, pr: p.number, cwd: p.cwd })}
          onOpenAgent={(item) => onWorker?.(item)}
          remove={removable && <RemoveButton label={`Close #${p.number}`} />}
          agentIcons={agentIcons?.(p)}
        >
          <PrMark p={p} agents={workOn(workers, p.headRefName)} />
          <span className="label">{`${grouping === "branch" ? pre(p.cwd) : ""}#${p.number} ${p.headRefName}`}</span>
          <PrBadges p={p} workers={workers} verdicts={verdicts} />
        </PrRow>,
        below(p, depth, blocks[i].inBlock && !blocks[i].ends ? "in-block" : ""),
      ])}
      {children}
    </ul>
  );
}
