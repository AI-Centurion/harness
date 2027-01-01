import { useState } from "react";
import { ServiceIcon } from "./ServiceIcon";
import { type Conversation, KIND_NAMES } from "./types";

const time = new Intl.DateTimeFormat(undefined, { hour: "2-digit", minute: "2-digit" });
const day = new Intl.DateTimeFormat(undefined, { day: "numeric", month: "short" });

function when(seconds: number) {
  const date = new Date(seconds * 1000);
  return (date.toDateString() === new Date().toDateString() ? time : day).format(date);
}

export function ConversationList({ conversations, onOpen }: { conversations: Conversation[]; onOpen: (id: number) => void }) {
  const [search, setSearch] = useState("");
  const wanted = search.trim().toLowerCase();
  const shown = conversations.filter((c) => c.name.toLowerCase().includes(wanted));
  return (
    <>
      <input className="inbox-search" type="search" placeholder="Search names" aria-label="Search names" value={search} onChange={(e) => setSearch(e.target.value)} />
      <ul className="inbox-list" aria-label="Conversations">
        {shown.map((c) => (
          <li key={c.id}>
            <button className={c.unread > 0 && !c.muted ? "unread" : undefined} onClick={() => onOpen(c.id)}>
              <span className="inbox-name">
                <ServiceIcon service={c.service} /> {c.name}
              </span>
              <span className="inbox-when">{when(c.last_at)}</span>
              <span className="inbox-last">
                {c.last_from_me && "You: "}
                {c.last_text || KIND_NAMES[c.last_kind]}
              </span>
              {c.muted ? <span className="inbox-when">Muted</span> : c.unread > 0 && <span className="inbox-unread">{c.unread}</span>}
            </button>
          </li>
        ))}
      </ul>
    </>
  );
}
