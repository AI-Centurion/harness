import { Fragment, useEffect, useLayoutEffect, useRef, useState } from "react";
import { ClaudeButtons } from "../chat/ClaudeButtons";
import { ChatMessage } from "./ChatMessage";
import { ConversationAbout } from "./ConversationAbout";
import { EmailMessage } from "./EmailMessage";
import { EmailReplyBox } from "./EmailReplyBox";
import { ReplyBox } from "./ReplyBox";
import { type Conversation, isEmailService, type Message } from "./types";

const time = new Intl.DateTimeFormat(undefined, { hour: "2-digit", minute: "2-digit" });
const day = new Intl.DateTimeFormat(undefined, { weekday: "long", day: "numeric", month: "long" });

// One conversation from a messaging service in Collaborate, its newest message at the bottom, with the reply box
// under it and the buttons that hand it to Claude. With Claude in, a line sits above the first message it has not seen.
// An email thread shows its newest email open and the earlier ones folded.
export function ConversationView({ conversation, messages, busy, onMute, onSent, onBringIn, onUpdate }: { conversation: Conversation; messages: Message[]; busy: boolean; onMute: () => void; onSent: () => void; onBringIn: () => void; onUpdate: () => void }) {
  const log = useRef<HTMLDivElement>(null);
  // Whether the newest message was in view, so a new one scrolls into view only then.
  const atEnd = useRef(true);
  // The emails the user folded or opened, against how they start.
  const [turned, setTurned] = useState<Set<number>>(new Set());
  const newest = messages[messages.length - 1];

  const toEnd = () => {
    const l = log.current;
    if (!l || !atEnd.current) return;
    // A long email is read from its start.
    const start = newest?.email ? (l.lastElementChild as HTMLElement).offsetTop - l.offsetTop : l.scrollHeight;
    l.scrollTop = Math.min(start, l.scrollHeight);
  };
  useLayoutEffect(toEnd, [messages]);
  // The reply box grows as photos and files are attached, which makes the log shorter.
  useEffect(() => {
    const observer = new ResizeObserver(toEnd);
    if (log.current) observer.observe(log.current);
    return () => observer.disconnect();
  });

  const unseen = messages.filter((m) => !m.seen_by_claude);
  const firstUnseen = conversation.agent_item === null ? null : unseen[0]?.id;
  const sent = () => {
    atEnd.current = true;
    onSent();
  };
  const turn = (id: number) =>
    setTurned((ids) => {
      const next = new Set(ids);
      if (!next.delete(id)) next.add(id);
      return next;
    });
  const claude = <ClaudeButtons conversation={conversation} unseen={unseen.length} busy={busy} onBringIn={onBringIn} onUpdate={onUpdate} />;

  return (
    <>
      <ConversationAbout conversation={conversation} onMute={onMute} />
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
          const at = time.format(m.sent_at * 1000);
          return (
            <Fragment key={m.id}>
              {(!before || day.format(before.sent_at * 1000) !== date) && <p className="inbox-day">{date}</p>}
              {m.id === firstUnseen && <p className="slack-unseen">claude unseen from this point</p>}
              {m.email ? (
                <EmailMessage message={m} email={m.email} time={at} folded={(m === newest) === turned.has(m.id)} onFold={() => turn(m.id)} />
              ) : (
                <ChatMessage message={m} named={conversation.group && !m.from_me && before?.sender !== m.sender} time={at} onLoad={toEnd} />
              )}
            </Fragment>
          );
        })}
      </div>
      {newest?.email ? (
        <EmailReplyBox newest={newest} conversation={conversation.id} onSent={sent}>
          {claude}
        </EmailReplyBox>
      ) : (
        <>
          {!isEmailService(conversation.service) && <ReplyBox conversation={conversation.id} service={conversation.service} onSent={sent} />}
          {claude}
        </>
      )}
    </>
  );
}
