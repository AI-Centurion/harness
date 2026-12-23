import { useRef } from "react";
import { type QueueItem } from "../util";
import { type QueueDrag } from "./rowClasses";
import { type RowContext } from "./rowContext";
import { SectionHeading } from "./SectionHeading";
import { ItemList } from "./ItemList";
import { WorkingLimit } from "./WorkingLimit";
import { useNarrow, WORKING_LIMIT_MIN_WIDTH } from "./useNarrow";
import { WorkingLimitMenu } from "./WorkingLimitMenu";

export function WorkingSection({ project, section, limit, drag, env }: { project: string; section: QueueItem[]; limit: [number, number] | null; drag: QueueDrag | null; env: RowContext }) {
  const head = useRef<HTMLDivElement>(null);
  const narrow = useNarrow(head, WORKING_LIMIT_MIN_WIDTH);
  const Limit = narrow ? WorkingLimitMenu : WorkingLimit;
  return (
    <section className={drag?.to === "working" ? "queue-section drop" : "queue-section"} data-to="working">
      <div className="queue-section-head queue-heading-working" ref={head}>
        <SectionHeading count={section.length} label="In progress" dot="working" />
        {limit && <Limit project={project} limit={limit} call={env.call} busy={env.busy.project} />}
      </div>
      <ItemList section={section} empty="Nothing running" env={env} />
    </section>
  );
}
