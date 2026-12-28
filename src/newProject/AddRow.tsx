import type { ReactNode } from "react";
import type { AddState } from "./useAdding";

const ACTION: Record<AddState["state"], string> = { adding: "Adding…", added: "✓ Added", failed: "Try again" };

// A repository or folder on the page: its name and details, and a button that adds it to the project, which shows
// how the adding goes; the button's label names it in full, `label`. A failed one shows its error under it.
export function AddRow({ name, label: fullName, detail, state, cloning, onAdd }: { name: string; label: string; detail: ReactNode; state: AddState | undefined; cloning?: boolean; onAdd: () => void }) {
  const action = !state ? "Add" : state.state === "adding" && cloning ? "Cloning…" : ACTION[state.state];
  return (
    <li className={state?.state === "added" ? "added" : undefined}>
      <span className="add-row-text" title={fullName}>
        <span className="add-row-name">{name}</span>
        {detail && <small>{detail}</small>}
      </span>
      <button type="button" aria-label={`${action} ${fullName}`} disabled={state?.state === "adding" || state?.state === "added"} onClick={onAdd}>
        {action}
      </button>
      {state?.state === "failed" && (
        <p className="error" role="alert">
          {state.error}
        </p>
      )}
    </li>
  );
}
