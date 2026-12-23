import { type QueueItem } from "../util";
import { type RowContext } from "./rowContext";
import { QueueRow } from "./QueueRow";
import { Fold } from "./Fold";

// A section's items, folded away while Archive is open; with none, the line `empty`.
export function ItemList({ section, empty, to, archive, env }: { section: QueueItem[]; empty?: string; to?: string; archive: boolean; env: RowContext }) {
  return (
    <Fold open={!archive}>
      {section.length > 0 ? (
        <ol className="list">
          {section.map((i) => (
            <QueueRow key={i.id} item={i} section={section} to={to} env={env} />
          ))}
        </ol>
      ) : (
        <p className="muted queue-empty">{empty}</p>
      )}
    </Fold>
  );
}
