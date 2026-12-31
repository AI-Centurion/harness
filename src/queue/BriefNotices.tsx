import { type QueueItem } from "../util";
import { QueuePrLink } from "./QueuePrLink";

// The item's pull request while it waits on checks or review, and why its triage or work failed, or why a bundle's
// worker left it out of its pull request.
export function BriefNotices({ item, onPr }: { item: QueueItem; onPr: (number: number, cwd: string) => void }) {
  return (
    <>
      {(item.state === "checks" || item.state === "review") && item.pr_number && <QueuePrLink item={item} onPr={onPr} />}
      {item.error && ["failed", "work_failed", "queued"].includes(item.state) && <p className="error">{item.error}</p>}
    </>
  );
}
