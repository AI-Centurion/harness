// What someone the owner invited to read Harness sees in place of the controls that would change it.
import { type Whoami, useMe } from "./sharing";

// The owner's name, or "the owner" while the back end has not said it.
const ownerOf = (me: Whoami) => me.owner || "the owner";

// The strip across the top of the window. The phone shows only its first words.
export function ReadOnlyBanner({ me }: { me: Whoami }) {
  const on = me.mac ? ` on ${me.mac}` : "";
  return (
    <div className="read-only-banner" role="status">
      <strong>Read only</strong>
      <span className="read-only-long">
        You're viewing {ownerOf(me)}'s Harness{on}. Nothing you click here changes it.
      </span>
      <span className="read-only-short">{ownerOf(me)}'s Harness</span>
    </div>
  );
}

// In the project's bar, where New chat and the Production switch are for the owner.
export function ReadOnlyChip() {
  return <span className="read-only-chip">Read only</span>;
}

// In place of the box for messages to Claude.
export function ReadOnlyNote() {
  const owner = ownerOf(useMe());
  return (
    <p className="log-send muted read-only-note">
      Read only. Only {owner} can message Claude here. Talk to {owner} in the chat.
    </p>
  );
}
