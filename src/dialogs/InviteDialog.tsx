import { useEffect, useRef, useState } from "react";
import { invoke } from "../transport";
import { readPairingUrl, type RemoteStatus } from "../phone";
import { type Person, matching } from "../sharing";
import type { ChatInfo } from "../chat";
import { byName, type Group, nameKey } from "./byName";
import { PersonRow } from "./PersonRow";
import { InvitedBadge } from "./InvitedBadge";
import { ShareLink } from "./ShareLink";

// What the list of people to invite says when it is empty.
function emptyMessage(query: string, onlineOnly: boolean) {
  if (onlineOnly) return query ? `Nobody online matches “${query}”.` : "Nobody else is online.";
  return query ? `Nobody on the network matches “${query}”.` : "Everyone on the network is invited.";
}

// Lets the owner invite people on the tailnet to `chat`, and take the invite back. Each change applies at once.
export function InviteDialog({ chat, onClose }: { chat: ChatInfo; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [people, setPeople] = useState<Person[] | null>(null);
  const [query, setQuery] = useState("");
  const [onlineOnly, setOnlineOnly] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  // Undefined until Harness answers; null when phone access is off or the answer fails.
  const [link, setLink] = useState<string | null | undefined>(undefined);

  const load = () => invoke<Person[]>("tailnet_people", { chat: chat.id }).then(setPeople, (e) => (setPeople([]), setError(String(e))));
  useEffect(() => {
    dialog.current?.showModal();
    load();
    invoke<RemoteStatus>("remote_access").then((s) => setLink(readPairingUrl(s) ?? null), () => setLink(null));
  }, []);

  async function change(call: Promise<unknown>) {
    setBusy(true);
    try {
      await call;
      setError(null);
      await load();
    } catch (e) {
      setError(String(e));
    }
    setBusy(false);
  }
  const invite = (groups: Group[]) =>
    change(invoke("invite_people", { chat: chat.id, people: groups.flatMap((g) => g.members).map(({ login, name }) => ({ login, name })) }));
  const remove = (g: Group) => change(Promise.all(g.members.map((m) => invoke("remove_invite", { chat: chat.id, login: m.login }))));

  const groups = byName(people ?? []);
  const invited = groups.filter((g) => g.invited);
  const others = matching(groups.filter((g) => !g.invited && (!onlineOnly || g.online)), query);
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
          People on your Tailscale network. Everyone you invite joins this chat and can read the projects in it, and
          nothing else in Harness. They can ask the chat's Claude; only you can message the Claude sessions in a project.
        </p>
      )}
      <ShareLink url={link} />
      <h3>Invited · read access</h3>
      {invited.length ? (
        <ul className="invite-badges">
          {invited.map((p) => (
            <InvitedBadge key={nameKey(p.name)} person={p} busy={busy} onRemove={() => remove(p)} />
          ))}
        </ul>
      ) : (
        <p className="muted">{people ? "Nobody yet." : "Asking Tailscale…"}</p>
      )}
      <div className="settings-row invite-search">
        <input type="search" aria-label="Add someone" placeholder="Add someone: name or email" value={query} onChange={(e) => setQuery(e.target.value)} />
        <label>
          <input type="checkbox" role="switch" className="switch" aria-label="Online only" checked={onlineOnly} onChange={(e) => setOnlineOnly(e.target.checked)} />
          <span>Online</span>
        </label>
        {others.length > 1 && query.trim() && (
          <button type="button" className="close" disabled={busy} onClick={() => invite(others)}>
            Invite all {others.length}
          </button>
        )}
      </div>
      {people && (
        <ul className="list invite-people">
          {others.map((p) => (
            <PersonRow key={nameKey(p.name)} person={p} busy={busy} onClick={() => invite([p])} />
          ))}
          {!others.length && <li className="muted">{emptyMessage(query.trim(), onlineOnly)}</li>}
        </ul>
      )}
      {error && <p className="error">{error}</p>}
      <p className="muted">
        People you invite open this link on a device signed in to your Tailscale network; Tailscale tells Harness who
        they are, so they need no token. Devices with no signed-in person, such as servers, can't be invited.
      </p>
      <div className="settings-row settings-actions">
        <button type="button" className="close" data-primary onClick={() => dialog.current?.close()}>
          Done
        </button>
      </div>
    </dialog>
  );
}
