import { type QueueItem } from "../util";
import { type RowContext } from "./rowContext";
import { SectionHeading } from "./SectionHeading";
import { ItemList } from "./ItemList";

// A section shown only while it has items, Review or Clarify.
export function NonEmptySection({ label, dot, section, env }: { label: string; dot: "clarify" | "review"; section: QueueItem[]; env: RowContext }) {
  if (!section.length) return null;
  return (
    <section className="queue-section">
      <SectionHeading count={section.length} label={label} dot={dot} />
      <ItemList section={section} env={env} />
    </section>
  );
}
