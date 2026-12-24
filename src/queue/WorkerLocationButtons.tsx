import { type QueueCall, type QueueItem, type WorkerLocation, workerLocation } from "../util";
import { inWorking } from "./queueSections";

// Why where the item's worker runs can't be changed, or null when it can: no worker has ever started on it, or is
// starting. Harness does a "merged" item itself, and the worker of the ticket a nested one is under does it too.
export function workerLocationLock(item: QueueItem): string | null {
  if (item.kind === "merged") return "Harness does this item itself, so there is no worker to place.";
  if (item.lead_id !== null) return "The worker of the ticket this one is nested under does it, so it runs where that ticket's worker runs.";
  if (item.archived_at) return "This ticket is archived, so where it runs can't change.";
  if (item.state === "talking") return "This is a conversation, so where it runs can't change.";
  if (item.worker_started) return "A worker has already started on this ticket, so where it runs can't change.";
  if (inWorking(item)) return "A worker is starting on this ticket, so where it runs can't change.";
  return null;
}

const LOCATIONS: { location: WorkerLocation; label: string }[] = [
  { location: "GitHub", label: "GitHub" },
  { location: "Mac", label: "Local Mac" },
];

// Where the item's worker will run, as two joined buttons. `lead`: the ticket a nested item is under, whose location
// is the one shown. When the location can't change, both buttons are aria-disabled and the title says why. `busy`: a command runs on the item, so both are disabled.
// GitHub is aria-disabled, not disabled, when the item cannot run there: it keeps its tooltip, which says why, and can
// be reached with the keyboard.
export function WorkerLocationButtons({ item, lead, call, busy }: { item: QueueItem; lead?: QueueItem; call: QueueCall; busy: boolean }) {
  const chosen = workerLocation((lead ?? item).text);
  const lock = workerLocationLock(item);
  return (
    <span className="segmented-buttons" role="radiogroup" aria-label="Worker location">
      {LOCATIONS.map(({ location, label }) => {
        const blocker = location === "GitHub" ? item.github_blocker : null;
        const choose = () => !lock && !blocker && location !== chosen && call("set_worker_location", { id: item.id, location });
        return (
          <button key={location} type="button" role="radio" aria-checked={location === chosen} aria-disabled={!!lock || !!blocker || undefined} title={lock ?? blocker ?? "Where the worker runs"} disabled={busy} onClick={choose}>
            {label}
          </button>
        );
      })}
    </span>
  );
}
