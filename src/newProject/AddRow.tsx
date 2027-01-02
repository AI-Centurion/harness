import type { ReactNode } from "react";
import type { AddState } from "./useAdding";

const ACTION: Record<AddState["state"], string> = { adding: "Adding…", added: "✓ Added", failed: "Try again" };

// A repository, folder or Google Drive file on the page: its name and details, and a button that adds it to the project, which shows
// how the adding goes; the button's label names it in full, `label`. A failed one shows its error under it.
export function AddRow({ icon, name, label: fullName, detail, state, cloning, onAdd }: { icon?: ReactNode; name: string; label: string; detail: ReactNode; state: AddState | undefined; cloning?: boolean; onAdd: () => void }) {
  const action = chooseButtonLabel(state, cloning);
  const status = state?.state;
  return (
    <li className={status === "added" ? "added" : undefined}>
      {icon}
      <span className="add-row-text" title={fullName}>
        <span className="add-row-name">{name}</span>
        {detail && <small>{detail}</small>}
      </span>
      <button type="button" aria-label={`${action} ${fullName}`} disabled={status === "adding" || status === "added"} onClick={onAdd}>
        {action}
      </button>
      <AddError state={state} />
    </li>
  );
}

function chooseButtonLabel(state: AddState | undefined, cloning: boolean | undefined) {
  if (!state) return "Add";
  return state.state === "adding" && cloning ? "Cloning…" : ACTION[state.state];
}

function AddError({ state }: { state: AddState | undefined }) {
  if (state?.state !== "failed") return null;
  return (
    <p className="error" role="alert">
      {state.error}
    </p>
  );
}
