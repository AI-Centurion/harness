import { useEffect, useRef, useState } from "react";
import { type QueueItem } from "../util";
import { type RowContext } from "./rowContext";
import { RetryOrDelete } from "./RetryOrDelete";

// What can be done with an item that stopped: a failed triage or failed or stopped work, retried or deleted. A queued
// ticket that a bundle's worker left out of its pull request shows why.
export function RowActions({ item, env }: { item: QueueItem; env: RowContext }) {
  const { call, onDelete } = env;
  const busy = env.busy.items.has(item.id);
  if (item.state === "queued" && item.error) return <p className="error">{item.error}</p>;
  if (item.state === "failed") return <RetryOrDelete error={item.error} busy={busy} onRetry={() => call("retry_queue_item", { id: item.id })} onDelete={() => onDelete(item)} />;
  if (item.state === "work_failed") return <RetryOrDelete error={item.error} busy={busy} onRetry={() => call("retry_work", { id: item.id })} onDelete={() => onDelete(item)} />;
  if (item.state === "stopped") return <RetryOrDelete error={null} busy={busy} onRetry={() => call("retry_work", { id: item.id })} onDelete={() => onDelete(item)} />;
  return null;
}

// The Archive button of an item in review, drawn at the right end of its card's links row. With an open pull request it
// opens the dialog that asks about that pull request; without one, the button asks for a second click on itself.
export function ArchiveAction({ item, env }: { item: QueueItem; env: RowContext }) {
  const [confirming, setConfirming] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const openPr = item.pr_merged ? null : item.pr_number;
  const asking = confirming && !openPr;
  useEffect(() => {
    if (!asking) return;
    const reset = () => setConfirming(false);
    const away = (e: PointerEvent) => {
      if (!button.current?.contains(e.target as Node)) reset();
    };
    const key = (e: KeyboardEvent) => e.key === "Escape" && reset();
    const left = (e: FocusEvent) => e.relatedTarget && reset();
    const node = button.current;
    document.addEventListener("pointerdown", away, true);
    document.addEventListener("keydown", key);
    node?.addEventListener("focusout", left);
    return () => {
      document.removeEventListener("pointerdown", away, true);
      document.removeEventListener("keydown", key);
      node?.removeEventListener("focusout", left);
    };
  }, [asking]);
  if (item.state !== "review") return null;
  const click = () => {
    if (openPr) return env.onArchive(item);
    if (!asking) return setConfirming(true);
    setConfirming(false);
    env.onArchiveNow(item);
  };
  return (
    <div className="queue-actions">
      <button ref={button} disabled={env.busy.items.has(item.id)} onClick={click}>{asking ? "Confirm archive" : "Archive"}</button>
    </div>
  );
}
