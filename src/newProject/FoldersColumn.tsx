import { useState } from "react";
import { PlaceCard } from "./PlaceCard";
import type { Adding } from "./useAdding";
import { useFolderPlaces } from "./useFolderPlaces";

// The folders half of the new project page: a card for each place folders are added from, a search across them, and,
// on the Mac, a button that adds another place.
export function FoldersColumn({ adding }: { adding: Adding }) {
  const { places, error, addPlace, createFolder } = useFolderPlaces();
  const [query, setQuery] = useState("");
  return (
    <section className="source-column" aria-labelledby="folders-heading">
      <header>
        <h2 id="folders-heading">Folders on this Mac</h2>
        {addPlace && (
          <button type="button" className="link" onClick={() => void addPlace()}>
            + Add a place
          </button>
        )}
      </header>
      <input type="search" className="source-search" aria-label="Search folders" placeholder="Search folders" value={query} onChange={(e) => setQuery(e.target.value)} />
      {error && <p className="error">{error}</p>}
      {!places && !error && <p className="muted">Loading…</p>}
      {places?.map((p) => <PlaceCard key={p.location} place={p} query={query.trim()} adding={adding} onCreate={(name) => createFolder(p.location, name)} />)}
    </section>
  );
}
