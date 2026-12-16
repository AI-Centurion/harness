import { useEffect, useRef } from "react";
import { type ChatInfo, type ChatProject } from "./types";

// A guest's list of the chat's projects, each opening it in the main pane.
export function ChatProjectsDialog({ chat, named, onProject, onClose }: { chat: ChatInfo; named: ChatProject[]; onProject: (id: string) => void; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => dialog.current?.showModal(), []);
  const open = (id: string) => {
    dialog.current?.close();
    onProject(id);
  };
  return (
    <dialog ref={dialog} className="connect" aria-labelledby="chat-projects-title" onClose={onClose}>
      <h2 id="chat-projects-title">Projects in {chat.title}</h2>
      {named.length ? (
        <ul className="list">
          {named.map((p) => (
            <li key={p.id}>
              <button type="button" className="chat-project" onClick={() => open(p.id)}>
                {p.name}
              </button>
            </li>
          ))}
        </ul>
      ) : (
        <p className="muted">This chat has no projects yet.</p>
      )}
      <div className="settings-row settings-actions">
        <button type="button" className="close" data-primary onClick={() => dialog.current?.close()}>
          Done
        </button>
      </div>
    </dialog>
  );
}
