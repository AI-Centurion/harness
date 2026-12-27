import { type ReactNode, type Ref } from "react";
import { Dot } from "../queue";

export type GroupDot = "asking" | "blocked" | "ready" | "unread";

// A collapsed group: a small button with its icon, the `count` of rows it hides, its `dot` and how many rows are
// `waiting`, which the panel's styles move to a row at its foot, with the group's `warning` beside it.
export function FoldedGroup({
  text,
  icon,
  count,
  dot,
  waiting,
  warning,
  headRef,
  onUnfold,
}: {
  text: string;
  icon: ReactNode;
  count: number | undefined;
  dot?: GroupDot;
  waiting?: { count: number; label: string };
  warning?: ReactNode;
  headRef?: Ref<HTMLButtonElement>;
  onUnfold: () => void;
}) {
  const label = foldedGroupLabel(text, count, waiting?.label, dot);
  return (
    <>
      <button ref={headRef} className="shut" aria-label={label} title={label} aria-expanded={false} onClick={onUnfold}>
        {icon}
        {(count !== undefined || dot || waiting) && (
          <span aria-hidden="true">
            {count}
            {dot && <Dot kind={dot} />}
            {waiting && <span className="waiting">{waiting.count}</span>}
          </span>
        )}
      </button>
      {warning && <span className="shut-warning">{warning}</span>}
    </>
  );
}

// What the folded button says to screen readers and on hover: the group's words, then what it hides and why to open it.
function foldedGroupLabel(text: string, count: number | undefined, waitingLabel: string | undefined, dot: GroupDot | undefined) {
  const dotLabel = dot && (dot === "unread" ? "something here changed" : "something here is waiting for you");
  return [text, count !== undefined && `${count} hidden`, waitingLabel, dotLabel].filter(Boolean).join(", ");
}
