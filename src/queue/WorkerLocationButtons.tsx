import { type QueueCall, type QueueItem, type WorkerLocation, workerLocation } from "../util";
import { inWorking } from "./queueSections";

// Whether where the item's worker runs can still be chosen: no worker has ever started on it, or is starting. Harness
// does a "merged" item itself, and the worker of the ticket a nested one is under does it too, so neither has a choice.
export const canChooseWorkerLocation = (item: QueueItem) =>
  !item.worker_started && !inWorking(item) && !item.archived_at && item.state !== "talking" && item.kind !== "merged" && item.lead_id === null;

const LOCATIONS: { location: WorkerLocation; label: string }[] = [
  { location: "GitHub", label: "GitHub" },
  { location: "Mac", label: "Local Mac" },
];

// Where the item's worker will run, as two joined buttons. `busy`: a command runs on the item, so both are disabled.
// GitHub is aria-disabled, not disabled, when the item cannot run there: it keeps its tooltip, which says why, and can
// be reached with the keyboard.
export function WorkerLocationButtons({ item, call, busy }: { item: QueueItem; call: QueueCall; busy: boolean }) {
  const chosen = workerLocation(item.text);
  return (
    <span className="segmented-buttons" role="radiogroup" aria-label="Worker location">
      {LOCATIONS.map(({ location, label }) => {
        const blocker = location === "GitHub" ? item.github_blocker : null;
        const choose = () => !blocker && location !== chosen && call("set_worker_location", { id: item.id, location });
        return (
          <button key={location} type="button" role="radio" aria-checked={location === chosen} aria-disabled={!!blocker || undefined} title={blocker ?? "Where the worker runs"} disabled={busy} onClick={choose}>
            {label}
          </button>
        );
      })}
    </span>
  );
}
