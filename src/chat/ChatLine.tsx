import { type ChatMessage, type OpenVote } from "./types";
import { type ShownPane } from "./shownPane";
import { hhmm } from "./format";
import { LineVote } from "./LineVote";
import { VoteLine } from "./VoteLine";
import { ChatText } from "./ChatText";

type ChatLineProps = {
  m: ChatMessage;
  tone: string;
  owner: boolean;
  ownerName: string;
  shown: ShownPane | null;
  busy: boolean;
  // The open vote on this line, if any, and the login of this window's person.
  vote: OpenVote | undefined;
  login: string;
  onForward: () => void;
  onStartVote: () => void;
  // The first line others posted that was unread when the chat showed, where the list starts.
  firstUnread: boolean;
};

export function ChatLine({ m, tone, owner, ownerName, shown, busy, vote, login, onForward, onStartVote, firstUnread }: ChatLineProps) {
  const name = <span className={`chat-name tone-${tone}`}>{m.name}</span>;
  if (m.kind === "vote") return <VoteLine m={m} name={name} firstUnread={firstUnread} />;
  return (
    <li data-anchor={`chat-line:${m.id}`} className={`chat-line chat-${m.kind}`} data-first-unread={firstUnread || undefined}>
      <div className="chat-meta">
        {name} <time dateTime={m.at}>{hhmm(m.at)}</time> <LineVote m={m} vote={vote} login={login} onStart={onStartVote} />
      </div>
      <ChatText text={m.text} />
      {m.kind === "claude" &&
        (owner ? (
          shown?.pane && (
            <button className="chat-forward" disabled={busy} onClick={onForward}>
              Send to Claude in {shown.name}
            </button>
          )
        ) : (
          <p className="chat-forward muted">{ownerName} can send this to Claude</p>
        ))}
    </li>
  );
}
