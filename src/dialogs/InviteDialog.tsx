import { useEffect, useRef, useState } from "react";
import { invoke } from "../transport";
import { useInvites } from "../sharing";
import type { ChatInfo } from "../chat";
import { InvitedBadge } from "./InvitedBadge";
import { ShareLink } from "./ShareLink";

// Lets the owner make one-time invite links to `chat`, and take an invite back. Each change applies at once.
export function InviteDialog({ chat, onClose }: { chat: ChatInfo; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const { invites, reload } = useInvites(chat.id);
  const [link, setLink] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => dialog.current?.showModal(), []);

  async function change<T>(call: Promise<T>, then: (value: T) => void = () => {}) {
    setBusy(true);
    try {
      then(await call);
      setError(null);
      reload();
    } catch (e) {
      setError(String(e));
    }
    setBusy(false);
  }
  const create = () => change(invoke<string>("create_invite_link", { chat: chat.id }), setLink);
  const remove = (login: string) => change(invoke("remove_invite", { chat: chat.id, login }));

  return (
    <dialog ref={dialog} className="connect invite" aria-labelledby="invite-title" onClose={onClose}>
      <h2 id="invite-title">Invite people to {chat.title}</h2>
      {chat.all ? (
        <p className="invite-all-warning" role="note">
          This chat's context is All: everyone you invite can read every project in Harness, including projects you
          add later. They can ask the chat's Claude; only you can message the Claude sessions in a project.
        </p>
      ) : (
        <p>
          Everyone you invite joins this chat and can read the projects in it, and nothing else in Harness. They can ask
          the chat's Claude; only you can message the Claude sessions in a project.
        </p>
      )}
      <div className="settings-row">
        <button type="button" className="close" disabled={busy} onClick={create}>
          {link ? "Create another invite link" : "Create invite link"}
        </button>
      </div>
      {link && (
        <>
          <ShareLink url={link} />
          <p className="muted">
            Send it to one person. It works once, for the first browser that opens it, within 7 days. They type their
            name; nobody needs an account.
          </p>
        </>
      )}
      <h3>Invited · read access</h3>
      {invites?.length ? (
        <ul className="invite-badges">
          {invites.map((i) => (
            <InvitedBadge key={i.login} invite={i} busy={busy} onRemove={() => remove(i.login)} />
          ))}
        </ul>
      ) : (
        <p className="muted">{invites ? "Nobody yet." : "Loading…"}</p>
      )}
      {error && <p className="error">{error}</p>}
      <div className="settings-row settings-actions">
        <button type="button" className="close" data-primary onClick={() => dialog.current?.close()}>
          Done
        </button>
      </div>
    </dialog>
  );
}
