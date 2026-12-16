import { type QueueItem } from "../util";
import { type RowContext } from "./rowContext";
import { QueueRow } from "./QueueRow";
import { Fold } from "./Fold";

export function ItemList({ section, to, archive, env }: { section: QueueItem[]; to?: string; archive: boolean; env: RowContext }) {
  return (
    <Fold open={!archive}>
      <ol className="list">
        {section.map((i, n) => (
          <QueueRow key={i.id} item={i} section={section} n={n} to={to} env={env} />
        ))}
      </ol>
    </Fold>
  );
}
