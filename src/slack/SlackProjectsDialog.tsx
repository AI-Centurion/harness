import { type FormEvent, useEffect, useRef, useState } from "react";
import { tabName } from "./channelName";
import { type SlackProject, type SlackThread } from "./types";

// Changes a Slack conversation's projects, which the triager picked: the ones Bring in Claude tells Claude about, the
// first being where it works. The list is alphabetical, archived projects after the active ones and labelled as such;
// ticked projects keep their own order, and a newly ticked one goes last.
export function SlackProjectsDialog({ thread, projects, onSave, onClose }: { thread: SlackThread; projects: SlackProject[]; onSave: (projects: string[]) => Promise<unknown>; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [picked, setPicked] = useState(thread.projects);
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
    <dialog ref={dialog} className="connect" aria-labelledby="slack-projects-title" onClose={onClose}>
      <form onSubmit={save}>
        <h2 id="slack-projects-title">Projects in {tabName(thread)}</h2>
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
            Save
          </button>
        </div>
      </form>
    </dialog>
  );
}
