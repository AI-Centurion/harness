import { type QueueItem } from "../util";
import { type RowContext } from "./rowContext";
import { SectionHeading } from "./SectionHeading";
import { ItemList } from "./ItemList";

// A section shown only while it has items, Review or Clarify.
export function NonEmptySection({ label, dot, section, archive, onClose, env }: { label: string; dot: "clarify" | "review"; section: QueueItem[]; archive: boolean; onClose: () => void; env: RowContext }) {
  if (!section.length) return null;
  return (
    <section className="queue-section">
      <SectionHeading count={section.length} label={label} dot={dot} archive={archive} onClose={onClose} />
      <ItemList section={section} archive={archive} env={env} />
    </section>
  );
}
