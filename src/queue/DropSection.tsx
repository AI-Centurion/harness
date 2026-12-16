import { type FullLimits, MEMORY_SHORT, type QueueItem } from "../util";
import { type QueueDrag } from "./rowClasses";
import { type RowContext } from "./rowContext";
import { SectionHeading } from "./SectionHeading";
import { HeadingPandas } from "./HeadingPandas";
import { ItemList } from "./ItemList";

// A section that takes a drop, Next or Overnight, and its rows; its heading has a sad panda for each limit in `full`,
// and one while an item waits for memory.
export function DropSection({ to, label, section, drag, archive, onClose, env, full = null }: { to: string; label: string; section: QueueItem[]; drag: QueueDrag | null; archive: boolean; onClose: () => void; env: RowContext; full?: FullLimits | null }) {
  const drop = drag?.to === to && drag.before === null;
  const memory = section.some((i) => i.waiting === MEMORY_SHORT);
  return (
    <section className={drop ? "queue-section drop" : "queue-section"} data-to={to}>
      <SectionHeading label={label} dot="unread" archive={archive} onClose={onClose} marks={<HeadingPandas full={full} memory={memory} />} />
      {section.length > 0 && <ItemList section={section} to={to} archive={archive} env={env} />}
    </section>
  );
}
