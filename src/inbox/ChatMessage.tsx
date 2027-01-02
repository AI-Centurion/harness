import { MessageMedia } from "./MessageMedia";
import { type Message } from "./types";

// One chat message, with its sender when `named`. `time` is when it was sent, as shown.
export function ChatMessage({ message: m, named, time, onLoad }: { message: Message; named: boolean; time: string; onLoad: () => void }) {
  return (
    <div className={m.from_me ? "inbox-message from-me" : "inbox-message"}>
      {named && <strong>{m.sender}</strong>}
      {m.deleted ? (
        <em className="muted">Message deleted</em>
      ) : (
        <>
          <MessageMedia key={m.media_version} message={m} onLoad={onLoad} />
          {m.text && <span className="inbox-text">{m.text}</span>}
        </>
      )}
      <small>
        {m.edited && "Edited "}
        {time}
      </small>
    </div>
  );
}
