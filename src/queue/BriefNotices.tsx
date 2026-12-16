import { type QueueItem } from "../util";
import { QueuePrLink } from "./QueuePrLink";

// The item's pull request while it waits on checks or review, and why its triage or work failed.
export function BriefNotices({ item, onPr }: { item: QueueItem; onPr: (number: number, cwd: string) => void }) {
  return (
    <>
      {(item.state === "checks" || item.state === "review") && item.pr_number && <QueuePrLink item={item} onPr={onPr} />}
      {item.error && (item.state === "failed" || item.state === "work_failed") && <p className="error">{item.error}</p>}
    </>
  );
}
