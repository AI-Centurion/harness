import { type FormEvent, useEffect, useRef, useState } from "react";
import { type SlackProject } from "../slack/types";

// Changes the projects of the Slack, WhatsApp or text conversation `name`, `start` being those it has: the ones Bring in
// Claude tells Claude about, the first being where it works. `save`: what the button that saves them says. The list is alphabetical, archived projects after the active ones and labelled as such;
// ticked projects keep their own order, and a newly ticked one goes last.
export function ConversationProjectsDialog({ name, start, projects, save: saveLabel = "Save", onSave, onClose }: { name: string; start: string[]; projects: SlackProject[]; save?: string; onSave: (projects: string[]) => Promise<unknown>; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [picked, setPicked] = useState(start);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => dialog.current?.showModal(), []);
  const toggle = (id: string, on: boolean) => setPicked(on ? [...picked, id] : picked.filter((p) => p !== id));
  async function save(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    try {
      await onSave(picked);
      dialog.current?.close();
    } catch (e) {
      setError(String(e));
      setBusy(false);
    }
  }
  const byName = [...projects].sort((a, b) => a.name.localeCompare(b.name));
  const listed = [...byName.filter((p) => !p.archived), ...byName.filter((p) => p.archived)];
  return (
    <dialog ref={dialog} className="connect" aria-labelledby="conversation-projects-title" onClose={onClose}>
      <form onSubmit={save}>
        <h2 id="conversation-projects-title">Projects in {name}</h2>
        <p>Bring in Claude tells Claude about these projects, and starts it in the first one.</p>
        <ul className="list chat-context-list">
          {listed.map((p) => (
            <li key={p.id}>
              <label>
                <input type="checkbox" checked={picked.includes(p.id)} onChange={(e) => toggle(p.id, e.target.checked)} /> {p.name}
                {p.archived && <span className="muted">Archived</span>}
              </label>
            </li>
          ))}
          {!projects.length && <li className="muted">No projects yet.</li>}
        </ul>
        {error && <p className="error">{error}</p>}
        <div className="settings-row settings-actions">
          <button type="button" className="close" disabled={busy} onClick={() => dialog.current?.close()}>
            Cancel
          </button>
          <button className="close" data-primary disabled={busy}>
            {saveLabel}
          </button>
        </div>
      </form>
    </dialog>
  );
}
