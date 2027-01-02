import { type ReactNode, useState } from "react";
import { NameField } from "../project";
import { useRefocus } from "../util";
import { ServiceIcon } from "./ServiceIcon";
import { type Conversation } from "./types";

// Resolves to null once the person is named in Google Contacts, or the error.
export type NameContact = (id: number, name: string) => Promise<string | null>;

// A messaging conversation's tab. A double-click or F2 on the name of a person whose number is known edits it, which
// names them in the user's Google contacts too. `dot` goes after the name, and `children` after the picked tab's.
export function InboxTab({ conversation: c, selected, dot, onPick, onName, children }: { conversation: Conversation; selected: boolean; dot: ReactNode; onPick: () => void; onName: NameContact; children: ReactNode }) {
  const [naming, setNaming] = useState(false);
  const tabFocus = useRefocus();
  const startNaming = c.number === null ? undefined : () => setNaming(true);
  function stopNaming() {
    tabFocus.arm();
    setNaming(false);
  }
  if (naming)
    return (
      <NameField
        id={`name-contact-${c.id}`}
        label={`Name of ${c.number} in Google Contacts`}
        initial={c.name}
        onSubmit={async (name) => {
          const error = await onName(c.id, name);
          if (!error) stopNaming();
          return error;
        }}
        onCancel={stopNaming}
      />
    );
  return (
    <div className="chat-tab comment-tab" data-selected={selected}>
      <button
        ref={tabFocus.ref}
        role="tab"
        aria-selected={selected}
        className="chat-tab-pick"
        title={startNaming && "Double-click to name this person in Google Contacts"}
        onClick={onPick}
        onDoubleClick={startNaming}
        onKeyDown={(e) => {
          if (e.key !== "F2" || !startNaming) return;
          e.preventDefault();
          startNaming();
        }}
      >
        <ServiceIcon service={c.service} />
        <span>{c.name}</span>
        {dot}
      </button>
      {selected && children}
    </div>
  );
}
