import { type Worker, workOn } from "../util";
import { Dot } from "../queue";
import { type FolderPr, prKey } from "./folderPr";
import { PrBadges } from "./PrBadges";
import { type PrListRowProps } from "./PrList";
import { PrMark, prStatus } from "./PrMark";
import { PrName } from "./PrName";
import { PrRow } from "./PrRow";
import { RemoveButton } from "./RemoveButton";
import { type GroupedPr } from "./groupPrs";

// The status line under a row; none for an agent already listed under the row.
function findStatusLine(p: FolderPr, workers: Worker[], under: Map<string, Worker[]>) {
  const status = prStatus(p, workOn(workers, p.headRefName));
  return under.get(prKey(p))?.some((w) => w.id === status?.agent?.item) ? null : status;
}

// The classes that fit a row into the blue block of an expanded pull request.
const joinBlockClasses = (block: PrListRowProps["block"], expanded: boolean) =>
  [block.underExpanded && "in-block", block.ends && !expanded && "block-end"].filter(Boolean).join(" ");

// The pull request's name, with its repository in place of it or under it where the heading does not say it.
function PrNames({ row: { pr: p, repoPlace }, label }: { row: GroupedPr<FolderPr>; label: (cwd: string) => string }) {
  const repository = label(p.cwd);
  return (
    <span className="pr-names">
      <PrName name={repoPlace === "name" ? repository : p.headRefName} />
      {repoPlace === "underName" && <span className="pr-repository" title={repository}>{repository}</span>}
    </span>
  );
}

// One pull request in the list, and what `below` puts after it.
export function PrListRow({ row, block, list }: PrListRowProps) {
  const { pr: p, depth } = row;
  const { arranged, workers, verdicts, agentIcons, isExpanded } = list;
  const ready = arranged.ready(p);
  return (
    <>
      <PrRow
        p={p}
        depth={depth}
        blockClass={joinBlockClasses(block, isExpanded(p))}
        current={list.isOpen(p)}
        status={agentIcons ? prStatus(p, workOn(workers, p.headRefName)) : findStatusLine(p, workers, list.under)}
        onOpen={() => list.onView({ session: list.rowKey, pr: p.number, cwd: p.cwd })}
        onOpenAgent={(item) => list.onWorker?.(item)}
        remove={list.removable && <RemoveButton label={`Close #${p.number}`} />}
        agentIcons={agentIcons?.(p)}
      >
        {ready && <span className="gutter"><Dot kind="ready" /></span>}
        <PrMark p={p} ready={ready} agents={workOn(workers, p.headRefName)} />
        <span className="pr-number">#{p.number}</span>
        <PrNames row={row} label={list.label} />
        <PrBadges p={p} workers={workers} verdicts={verdicts} />
      </PrRow>
      {list.below(p, depth, block.inBlock && !block.ends ? "in-block" : "")}
    </>
  );
}
