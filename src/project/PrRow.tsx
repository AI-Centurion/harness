import { type CSSProperties, type ReactNode } from "react";
import { Dot } from "../queue";
import { type FolderPr } from "./folderPr";
import { type PrStatus } from "./PrMark";
import { PrStatusLine } from "./PrStatusLine";

type PrRowProps = {
  p: FolderPr;
  depth: number;
  // Classes of the Work group's row that fit it into the blue block of the expanded pull request above it.
  blockClass?: string;
  relevant: boolean;
  current: boolean;
  status: PrStatus | null;
  ready: boolean;
  onOpen: () => void;
  onOpenAgent: (item: number) => void;
  // A button after the row, such as the Work group's trash.
  remove?: ReactNode;
  // The Work group's row: the button with the pull request's agents at its right end, and a spinner after its name
  // while something runs, in place of the status line.
  agentIcons?: ReactNode;
  children: ReactNode;
};

export function PrRow({ p, depth, blockClass, relevant, current, status, ready, onOpen, onOpenAgent, remove, agentIcons, children }: PrRowProps) {
  const style = depth ? ({ "--depth": depth } as CSSProperties) : undefined;
  return (
    <li data-anchor={`pull-request:${p.number}`} className={remove ? `removable ${blockClass ?? ""}`.trim() : undefined} title={p.title}>
      <button
        className={relevant ? "item pr relevant" : "item pr"}
        style={style}
        aria-current={current ? "true" : undefined}
        onClick={onOpen}
      >
        {ready && <span className="gutter"><Dot kind="ready" /></span>}
        {children}
        {agentIcons !== undefined && status && <span className="spinner" role="img" aria-label={status.text} title={status.text} />}
      </button>
      {agentIcons}
      {remove}
      {agentIcons === undefined && status && <PrStatusLine status={status} depth={depth} onOpenAgent={onOpenAgent} />}
    </li>
  );
}
