import { useEffect, useRef, useState, type FormEvent } from "react";
import { invoke } from "../transport";
import type { ChatInfo, ChatProject } from "../chat";

// Picks the projects a chat is about: for `chat`, changing its projects; with no chat, starting one with a title.
// `start`: the projects ticked on opening, and `startAll` whether All is: every project in Harness, including ones
// added later. The chat's Claude, and the people invited to it, read only these projects.
export function ChatContextDialog({ chat, projects, start, startAll, onDone, onClose }: { chat: ChatInfo | null; projects: ChatProject[]; start: string[]; startAll: boolean; onDone: (chat: ChatInfo) => void; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [title, setTitle] = useState("");
  const [all, setAll] = useState(startAll);
  const [picked, setPicked] = useState(start);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => dialog.current?.showModal(), []);
  // Kept in the order the projects are listed.
  const toggle = (id: string, on: boolean) => setPicked(projects.map((p) => p.id).filter((p) => (p === id ? on : picked.includes(p))));
  async function save(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    try {
      const done = await (chat ? invoke<ChatInfo>("set_chat_context", { chat: chat.id, all, projects: picked }) : invoke<ChatInfo>("new_chat", { title, all, projects: picked }));
      onDone(done);
      dialog.current?.close();
    } catch (e) {
      setError(String(e));
      setBusy(false);
    }
  }
  return (
    <dialog ref={dialog} className="connect" aria-labelledby="chat-context-title" onClose={onClose}>
      <form onSubmit={save}>
        <h2 id="chat-context-title">{chat ? `Projects in ${chat.title}` : "New chat"}</h2>
        <p>This chat's Claude, and the people you invite to it, read only the projects you pick here.</p>
        {!chat && (
          <div className="settings-row">
            <input aria-label="Title" placeholder="Title (optional)" value={title} onChange={(e) => setTitle(e.target.value)} />
          </div>
        )}
        <label className="chat-context-all">
          <input type="checkbox" checked={all} onChange={(e) => setAll(e.target.checked)} /> All projects, including ones added later
        </label>
        <ul className="list chat-context-list">
          {projects.map((p) => (
            <li key={p.id}>
              <label>
                <input type="checkbox" disabled={all} checked={all || picked.includes(p.id)} onChange={(e) => toggle(p.id, e.target.checked)} /> {p.name}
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
            {chat ? "Save" : "Start chat"}
          </button>
        </div>
      </form>
    </dialog>
  );
}
