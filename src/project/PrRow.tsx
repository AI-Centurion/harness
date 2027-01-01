import { type CSSProperties, type ReactNode } from "react";
import { type FolderPr } from "./folderPr";
import { type PrStatus } from "./PrMark";

type PrRowProps = {
  p: FolderPr;
  depth: number;
  // Classes that fit the row into the blue block of the expanded pull request above it.
  blockClass?: string;
  current: boolean;
  // What runs on the pull request, shown as a spinner at the right end of the row.
  status: PrStatus | null;
  onOpen: () => void;
  // The trash button after the row.
  remove: ReactNode;
  // The button with the pull request's agents at the right end of the row.
  agentIcons: ReactNode;
  children: ReactNode;
};

export function PrRow({ p, depth, blockClass, current, status, onOpen, remove, agentIcons, children }: PrRowProps) {
  const style = depth ? ({ "--depth": depth } as CSSProperties) : undefined;
  return (
    <li data-anchor={`pull-request:${p.number}`} className={`removable ${blockClass ?? ""}`.trim()} title={p.title}>
      <button className="item pr" style={style} aria-current={current ? "true" : undefined} onClick={onOpen}>
        {children}
        {status && <span className="spinner" role="img" aria-label={status.text} title={status.text} />}
      </button>
      {agentIcons}
      {remove}
    </li>
  );
}
