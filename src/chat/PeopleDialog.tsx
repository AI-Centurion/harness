import { useEffect, useRef } from "react";
import { PlusIcon } from "../icons";
import { type ChatPerson } from "./people";

// The people by name, then Claude last.
function badgeOrder(people: ChatPerson[]): ChatPerson[] {
  const byName = [...people].sort((x, y) => x.name.localeCompare(y.name));
  return [...byName, { login: "claude", name: "Claude", note: "the chat's Claude", tone: "claude" }];
}

// Who is in the chat, and Claude, as badges. For the owner, an × in the badge of each person invited and, when `canInvite`, Add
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
      <ul className="chat-people-badges">
        {badgeOrder(people).map((p) => (
          <li key={p.login}>
            <span className={`chat-chip tone-${p.tone}`} title={p.note || undefined}>
              {p.name}
              {onRemove && p.tone.startsWith("guest") && (
                <button type="button" className="chat-chip-remove" aria-label={`Remove ${p.name}`} onClick={() => onRemove(p.login)}>
                  ×
                </button>
              )}
            </span>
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
