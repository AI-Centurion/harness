import { type QueueItem } from "../util";
import { type RowContext } from "./rowContext";
import { QueueRow } from "./QueueRow";

// A section's items; with none, the line `empty`.
export function ItemList({ section, empty, to, env }: { section: QueueItem[]; empty?: string; to?: string; env: RowContext }) {
  if (!section.length) return <p className="muted queue-empty">{empty}</p>;
  return (
    <ol className="list">
      {section.map((i) => (
        <QueueRow key={i.id} item={i} section={section} to={to} env={env} />
      ))}
    </ol>
  );
}
