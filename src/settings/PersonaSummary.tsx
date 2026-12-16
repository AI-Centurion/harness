import { type Persona } from "../util";

// A persona's row in the list: its name, a Harness badge for Harness's own, its description, and Open and Delete.
export function PersonaSummary({ persona, hasNewer, isOpen, onOpen, onDelete }: { persona: Persona; hasNewer: boolean; isOpen: boolean; onOpen: () => void; onDelete: () => void }) {
  return (
    <>
      <span>
        <strong>{persona.name || "(no name)"}</strong> {persona.role && <span className="persona-role">Harness</span>}{" "}
        <span className="muted">{persona.description}</span>
        {hasNewer && <span className="muted"> (a newer default is available)</span>}
      </span>
      <span className="accounts-confirm">
        <button className="close" aria-expanded={isOpen} disabled={isOpen} onClick={onOpen}>
          Open
        </button>
        {!persona.role && (
          <button className="close" aria-label={`Delete ${persona.name}`} onClick={onDelete}>
            Delete
          </button>
        )}
      </span>
    </>
  );
}
