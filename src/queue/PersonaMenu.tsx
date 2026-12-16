import { type Persona, type QueueItem } from "../util";

// The item's persona as a menu: No persona, the personas there are, and the item's own when it is not among them.
export function PersonaMenu({ item, personas, disabled, onPick }: { item: QueueItem; personas: Persona[] | null; disabled: boolean; onPick: (persona: string) => void }) {
  return (
    <select className="queue-badge" aria-label="Persona" disabled={disabled} value={item.persona ?? ""} onChange={(e) => onPick(e.target.value)}>
      <option value="">No persona</option>
      {(personas ?? []).map((p) => (
        <option key={p.name} value={p.name}>
          {p.name}
        </option>
      ))}
      {item.persona && !personas?.some((p) => p.name === item.persona) && <option value={item.persona}>{item.persona}</option>}
    </select>
  );
}
