import { Fragment, useEffect, useLayoutEffect, useRef } from "react";
import { invoke } from "../transport";
import { MessageMedia } from "./MessageMedia";
import { ReplyBox } from "./ReplyBox";
import type { Conversation, Message } from "./types";
import { usePolled } from "./usePolled";

const time = new Intl.DateTimeFormat(undefined, { hour: "2-digit", minute: "2-digit" });
const day = new Intl.DateTimeFormat(undefined, { weekday: "long", day: "numeric", month: "long" });

// One conversation, its newest message at the bottom, with the reply box under it. Showing it marks it read.
export function ConversationView({ conversation, reloadList }: { conversation: Conversation; reloadList: () => void }) {
  const [messages, reload] = usePolled<Message[]>("inbox_messages", { conversation: conversation.id }, 1000);
  const log = useRef<HTMLDivElement>(null);
  // Whether the newest message was in view, so a new one scrolls into view only then.
  const atEnd = useRef(true);
  const toEnd = () => {
    if (log.current && atEnd.current) log.current.scrollTop = log.current.scrollHeight;
  };
  useLayoutEffect(toEnd, [messages]);

  useEffect(() => {
    const read = () => {
      if (conversation.unread > 0 && document.hasFocus()) invoke("read_inbox_conversation", { conversation: conversation.id }).then(reloadList, () => {});
    };
    read();
    window.addEventListener("focus", read);
    return () => window.removeEventListener("focus", read);
  }, [conversation.id, conversation.unread, reloadList]);

  const mute = () => invoke("mute_inbox_conversation", { conversation: conversation.id, muted: !conversation.muted }).then(reloadList, () => {});
  return (
    <div className="inbox-conversation">
      <header>
        <h3>{conversation.name}</h3>
        <button onClick={mute}>{conversation.muted ? "Unmute" : "Mute"}</button>
      </header>
      <div
        className="inbox-log"
        ref={log}
        onScroll={(e) => {
          const l = e.currentTarget;
          atEnd.current = l.scrollHeight - l.scrollTop - l.clientHeight < 60;
        }}
      >
        {messages?.map((m, i) => {
          const date = day.format(m.sent_at * 1000);
          const before = messages[i - 1];
          return (
            <Fragment key={m.id}>
              {(!before || day.format(before.sent_at * 1000) !== date) && <p className="inbox-day">{date}</p>}
              <div className={m.from_me ? "inbox-message from-me" : "inbox-message"}>
                {conversation.group && !m.from_me && before?.sender !== m.sender && <strong>{m.sender}</strong>}
                {m.deleted ? (
                  <em className="muted">Message deleted</em>
                ) : (
                  <>
                    <MessageMedia message={m} onLoad={toEnd} />
                    {m.text && <span className="inbox-text">{m.text}</span>}
                  </>
                )}
                <small>
                  {m.edited && "Edited "}
                  {time.format(m.sent_at * 1000)}
                </small>
              </div>
            </Fragment>
          );
        })}
      </div>
      <ReplyBox
        conversation={conversation.id}
        onSent={() => {
          atEnd.current = true;
          void reload();
          reloadList();
        }}
      />
    </div>
  );
}
