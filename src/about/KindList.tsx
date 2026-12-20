import { byKind } from "./releaseKinds";
import { type NoteItem } from "./types";
import { WhatsNewItem } from "./WhatsNewItem";

// One list: features, then bug fixes, then chores.
export function KindList({ items }: { items: NoteItem[] }) {
  const c = byKind(items);
  return (
    <ul>
      {[...c.feature, ...c.bug, ...c.chore].map((item, i) => (
        <WhatsNewItem key={i} item={item} />
      ))}
    </ul>
  );
}
