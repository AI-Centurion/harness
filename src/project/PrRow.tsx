import { type CSSProperties, type ReactNode } from "react";
import { Dot } from "../queue";
import { type FolderPr } from "./folderPr";
import { type PrStatus } from "./PrMark";
import { PrStatusLine } from "./PrStatusLine";

type PrRowProps = {
  p: FolderPr;
  depth: number;
  stripe: boolean;
  relevant: boolean;
  current: boolean;
  status: PrStatus | null;
  ready: boolean;
  onOpen: () => void;
  onOpenAgent: (item: number) => void;
  // A button after the row, such as the WORK mockup's trash.
  remove?: ReactNode;
  children: ReactNode;
};

export function PrRow({ p, depth, stripe, relevant, current, status, ready, onOpen, onOpenAgent, remove, children }: PrRowProps) {
  const style = depth ? ({ "--depth": depth } as CSSProperties) : undefined;
  return (
    <li className={[stripe && "stripe", remove && "removable"].filter(Boolean).join(" ") || undefined} title={p.title}>
      <button
        className={relevant ? "item pr relevant" : "item pr"}
        style={style}
        aria-current={current ? "true" : undefined}
        onClick={onOpen}
      >
        {ready && <span className="gutter"><Dot kind="ready" /></span>}
        {children}
      </button>
      {remove}
      {status && <PrStatusLine status={status} depth={depth} onOpenAgent={onOpenAgent} />}
    </li>
  );
}
