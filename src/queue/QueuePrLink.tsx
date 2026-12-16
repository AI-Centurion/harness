import { openLink, type QueueItem } from "../util";

// A checks item's pull request: opens in Harness when its folder, or another folder that is a checkout of its
// repository, is on this Mac, else in the browser.
export function QueuePrLink({ item, onPr }: { item: QueueItem; onPr: (number: number, cwd: string) => void }) {
  return (
    <a
      className="queue-pr"
      href={item.pr_url ?? undefined}
      onClick={(e) => {
        e.preventDefault();
        if (item.pr_folder) onPr(item.pr_number!, item.pr_folder);
        else if (item.pr_url) openLink(item.pr_url, e.metaKey);
      }}
    >
      Pull request #{item.pr_number}
    </a>
  );
}
