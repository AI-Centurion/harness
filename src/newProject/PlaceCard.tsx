import { useState } from "react";
import { AddRow } from "./AddRow";
import { NewNameForm } from "./NewNameForm";
import type { FolderPlace } from "./types";
import type { Adding } from "./useAdding";

// One place folders are added from: the folders directly inside it that match `query`, and a form that creates a new
// folder there and adds it.
export function PlaceCard({ place, query, adding, onCreate }: { place: FolderPlace; query: string; adding: Adding; onCreate: (name: string) => Promise<string> }) {
  const [creating, setCreating] = useState(false);
  const folders = place.folders.filter((f) => f.name.toLowerCase().includes(query.toLowerCase()));
  async function create(name: string) {
    try {
      void adding.add({ kind: "folder", value: await onCreate(name) });
      return null;
    } catch (e) {
      return String(e);
    }
  }
  if (query && !folders.length) return null;
  return (
    <section className="source-card" aria-label={place.location}>
      <header>
        <b>{place.location}</b>
        <button type="button" className="link" onClick={() => setCreating(true)}>
          + New folder
        </button>
      </header>
      {creating && <NewNameForm label={`New folder in ${place.location}`} placeholder="Name of the new folder" onCreate={create} onClose={() => setCreating(false)} />}
      {place.error ? (
        <p className="error">{place.error}</p>
      ) : !place.folders.length ? (
        <p className="muted">No folders here yet.</p>
      ) : (
        <ul className="add-list scrolls">
          {folders.map((f) => {
            const item = { kind: "folder" as const, value: f.path };
            return <AddRow key={f.path} name={f.name} label={f.path} detail={null} state={adding.stateOf(item)} onAdd={() => void adding.add(item)} />;
          })}
        </ul>
      )}
    </section>
  );
}
