import { type Person, lastSeen } from "../sharing";

// One group in the Invite dialog on a single line: name, logins and when they were last seen, whether they are online,
// and the button that invites them or takes the invite back.
export function PersonRow({ person, busy, onClick }: { person: Person; busy: boolean; onClick: () => void }) {
  const detail = [person.login, lastSeen(person)].filter(Boolean).join(" · ");
  return (
    <li className="settings-row person">
      <span>
        <span>{person.name}</span>
        <span className="muted">{detail}</span>
      </span>
      <span className="presence online">{person.online ? "Online" : ""}</span>
      <button type="button" className="close" disabled={busy} aria-label={`${person.invited ? "Remove" : "Invite"} ${person.name}`} onClick={onClick}>
        {person.invited ? "Remove" : "Invite"}
      </button>
    </li>
  );
}
