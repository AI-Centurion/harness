import { itemTitle, type QueueItem } from "../util";
import { RobotHead } from "./RobotHead";
import { AutomergeFlame } from "./AutomergeFlame";
import { hasOrb, ItemOrbs } from "./ItemOrbs";
import { rowClass, tileTitle } from "./rowClasses";
import { showItem, showItemHint } from "./cardTargets";
import { fableReason, type RowContext } from "./rowContext";
import { ItemLinks } from "./ItemLinks";
import { RowMeta } from "./RowMeta";
import { RowActions } from "./RowActions";
import { MoveButtons } from "./MoveButtons";
import { inWorking, nestedIn } from "./queueSections";

// A triaging item moves too: it still holds every item below it from agents wherever it lands. So does a failed one.
const canMove = (item: QueueItem) => (item.state === "queued" && !item.starting) || item.state === "triaging" || item.state === "failed";

// Whether another Todo or Overnight ticket may be nested under the item (db/bundles.rs): it waits for a worker, works
// on no pull request of its own, and is nested under nothing.
const mayLead = (item: QueueItem) => ["queued", "triaging", "hold"].includes(item.state) && !item.starting && item.lead_id === null && item.kind === null && item.pr_number === null;

// What a click on a list row leaves alone: the controls in it do their own work.
const CONTROLS = "button, a, select, input, textarea, [role=menu], [role=menuitem]";

// An item of a section: a tile in the grid, with the title only, the hover text and the brief carrying the rest; a
// row in the list. `to` is the section a drop on it lands in. While a command runs on it, it says so with aria-busy.
export function QueueRow({ item, section, n, to, env }: { item: QueueItem; section: QueueItem[]; n: number; to?: string; env: RowContext }) {
  const movable = !env.phone && canMove(item);
  const busy = env.busy.items.has(item.id);
  const nested = nestedIn(item, section);
  const liProps = {
    className: rowClass(item, movable, env.drag, env.open, hasOrb(item, env.unread), nested),
    "data-id": item.id,
    "data-to": inWorking(item) ? undefined : to,
    "data-movable": movable || undefined,
    "data-lead": (!env.phone && mayLead(item)) || undefined,
    "aria-busy": busy || undefined,
  };
  if (env.grid)
    return (
      <li {...liProps} title={tileTitle(item, env.unread)} onClick={() => showItem(item, env)}>
        <ItemOrbs item={item} unread={env.unread} />
        <span className="muted">T{item.id}</span> <AutomergeFlame item={item} />
        {itemTitle(item)}
      </li>
    );
  const why = fableReason(item, env.verdicts);
  return (
    <li {...liProps} title={showItemHint(item, env.unread)} onClick={(e) => !(e.target as Element).closest(CONTROLS) && showItem(item, env)}>
      <ItemOrbs item={item} unread={env.unread} />
      <div className="queue-body">
        <RowMeta item={item} env={env} />
        <button
          className="queue-title"
          onClick={(e) => {
            e.stopPropagation();
            showItem(item, env);
          }}
        >
          {why && <RobotHead title={why} />}
          <AutomergeFlame item={item} />
          {itemTitle(item)}
        </button>
        <RowActions item={item} env={env} />
        {env.phone && canMove(item) && !nested && <MoveButtons item={item} section={section} n={n} call={env.call} busy={busy} />}
      </div>
      <ItemLinks item={item} env={env} />
    </li>
  );
}
