import { type ReactNode } from "react";
import { MODELS, type Persona, type QueueCall, type QueueItem } from "../util";
import { SIZES } from "./labels";
import { PersonaMenu } from "./PersonaMenu";

// An item's model, persona and size, each a menu that changes it in place, and `children` after them. `busy`: a
// command runs on the item, so the menus are disabled.
export function ItemBadges({ item, personas, call, busy, children }: { item: QueueItem; personas: Persona[] | null; call: QueueCall; busy: boolean; children?: ReactNode }) {
  const set = (field: string, value: string) => call("set_queue_item", { id: item.id, field, value });
  return (
    <span className="queue-badges">
      <select className="queue-badge model" aria-label="Model" disabled={busy} title={item.model_reason ?? "Model"} value={item.model ?? ""} onChange={(e) => set("model", e.target.value)}>
        {!item.model && <option value="">No model</option>}
        {MODELS.map((m) => (
          <option key={m} value={m}>
            {m}
          </option>
        ))}
      </select>
      <PersonaMenu item={item} personas={personas} disabled={busy} onPick={(persona) => set("persona", persona)} />
      {item.size && (
        <select className="queue-badge" aria-label="Size" disabled={busy} value={item.size} onChange={(e) => set("size", e.target.value)}>
          {SIZES.map((s) => (
            <option key={s} value={s}>
              {s}
            </option>
          ))}
        </select>
      )}
      {children}
    </span>
  );
}
