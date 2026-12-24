import { type ReactNode } from "react";
import { type View, type Worker, workOn } from "../util";
import { type FolderPr, prKey } from "./folderPr";
import { type PrGrouping } from "./groupPrs";
import { type Verdicts } from "./types";
import { isCommentedOn } from "./prFilters";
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
  commented: Record<string, number[] | string>;
  below: (p: FolderPr, depth: number) => ReactNode;
  // The Work group's button with the agents on a pull request, on its row; its rows are then not indented.
  agentIcons?: (p: FolderPr) => ReactNode;
  // The agents shown under each pull request's row (by `prKey`); an agent there is not repeated in the row's status line.
  under: Map<string, Worker[]>;
  // Whether each row has a trash button, as in the Work group.
  removable?: boolean;
  children: ReactNode;
};

export function PrList({ rows, arranged, grouping, pre, isOpen, relevant, rowKey, onView, onWorker, workers, verdicts, commented, below, agentIcons, under, removable, children }: PrListProps) {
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
          depth={agentIcons ? 0 : depth}
          stripe={i % 2 === 1}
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
          <PrBadges p={p} workers={workers} verdicts={verdicts} commented={isCommentedOn(commented, p)} />
        </PrRow>,
        below(p, depth),
      ])}
      {children}
    </ul>
  );
}
