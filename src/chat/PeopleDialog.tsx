import { useEffect, useRef } from "react";
import { PlusIcon } from "../icons";
import { type ChatPerson } from "./people";

// Who is in the chat, and Claude. For the owner, a Remove button on each person invited and, when `canInvite`, Add
// people, which opens the invite dialog.
export function PeopleDialog({ title, people, canInvite, onRemove, onInvite, onClose }: { title: string; people: ChatPerson[]; canInvite: boolean; onRemove?: (login: string) => void; onInvite: () => void; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const done = useRef<HTMLButtonElement>(null);
  // Done has the focus, not the first Remove, which Enter would otherwise press.
  useEffect(() => {
    dialog.current?.showModal();
    done.current?.focus();
  }, []);
  return (
    <dialog ref={dialog} className="connect chat-people-dialog" aria-labelledby="chat-people-title" onClose={onClose}>
      <h2 id="chat-people-title">People in {title}</h2>
      <ul className="list">
        {[...people, { login: "claude", name: "Claude", note: "the chat's Claude", tone: "claude" }].map((p) => (
          <li key={p.login} className="settings-row person">
            <span className={`chat-chip tone-${p.tone}`}>{p.name}</span>
            {p.note && <span className="muted">{p.note}</span>}
            {onRemove && p.tone.startsWith("guest") && (
              <button type="button" className="close" aria-label={`Remove ${p.name}`} onClick={() => onRemove(p.login)}>
                Remove
              </button>
            )}
          </li>
        ))}
      </ul>
      <div className="settings-row settings-actions">
        {canInvite && (
          <button type="button" className="close" onClick={onInvite}>
            <PlusIcon /> Add people
          </button>
        )}
        <button ref={done} type="button" className="close" data-primary onClick={() => dialog.current?.close()}>
          Done
        </button>
      </div>
    </dialog>
  );
}
