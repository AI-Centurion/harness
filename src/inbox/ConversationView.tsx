import { Fragment, useLayoutEffect, useRef } from "react";
import { ClaudeButtons } from "../chat/ClaudeButtons";
import { MessageMedia } from "./MessageMedia";
import { ReplyBox } from "./ReplyBox";
import { type Conversation, type Message, SERVICE_NAMES } from "./types";

const time = new Intl.DateTimeFormat(undefined, { hour: "2-digit", minute: "2-digit" });
const day = new Intl.DateTimeFormat(undefined, { weekday: "long", day: "numeric", month: "long" });

// One conversation from a messaging service in Collaborate, its newest message at the bottom, with the reply box
// under it and the buttons that hand it to Claude. With Claude in, a line sits above the first message it has not seen.
export function ConversationView({ conversation, messages, busy, onMute, onSent, onBringIn, onUpdate }: { conversation: Conversation; messages: Message[]; busy: boolean; onMute: () => void; onSent: () => void; onBringIn: () => void; onUpdate: () => void }) {
  const log = useRef<HTMLDivElement>(null);
  // Whether the newest message was in view, so a new one scrolls into view only then.
  const atEnd = useRef(true);
  const toEnd = () => {
    if (log.current && atEnd.current) log.current.scrollTop = log.current.scrollHeight;
  };
  useLayoutEffect(toEnd, [messages]);

  const unseen = messages.filter((m) => !m.seen_by_claude);
  const firstUnseen = conversation.agent_item === null ? null : unseen[0]?.id;

  return (
    <>
      <p className="slack-about muted">
        {SERVICE_NAMES[conversation.service]} {conversation.group ? "group" : "chat"}
        <button className="slack-mute" title="Closes the tab, and new messages no longer open it. Unmute on the service's page in Settings." onClick={onMute}>
          Mute
        </button>
      </p>
      <div
        className="inbox-log"
        ref={log}
        onScroll={(e) => {
          const l = e.currentTarget;
          atEnd.current = l.scrollHeight - l.scrollTop - l.clientHeight < 60;
        }}
      >
        {messages.map((m, i) => {
          const date = day.format(m.sent_at * 1000);
          const before = messages[i - 1];
          return (
            <Fragment key={m.id}>
              {(!before || day.format(before.sent_at * 1000) !== date) && <p className="inbox-day">{date}</p>}
              {m.id === firstUnseen && <p className="slack-unseen">claude unseen from this point</p>}
              <div className={m.from_me ? "inbox-message from-me" : "inbox-message"}>
                {conversation.group && !m.from_me && before?.sender !== m.sender && <strong>{m.sender}</strong>}
                {m.deleted ? (
                  <em className="muted">Message deleted</em>
                ) : (
                  <>
                    <MessageMedia key={m.media_version} message={m} onLoad={toEnd} />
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
          onSent();
        }}
      />
      <ClaudeButtons conversation={conversation} unseen={unseen.length} busy={busy} onBringIn={onBringIn} onUpdate={onUpdate} />
    </>
  );
}
