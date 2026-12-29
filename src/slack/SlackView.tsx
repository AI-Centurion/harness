import { Fragment, useRef } from "react";
import { openLink } from "../util";
import { ForwardedMessage } from "./ForwardedMessage";
import { SlackImages } from "./SlackImages";
import { SlackText } from "./SlackText";
import { senderToIgnore } from "./senderToIgnore";
import { slackTime } from "./slackTime";
import { type SlackMessage, type SlackThread } from "./types";
import { unseenFrom } from "./unseen";
import { useSlackScroll } from "./useSlackScroll";

// A Slack conversation: an Open in Slack link and the messages as plain text (other
// people's words: no pictures and no HTML) with each web address a link that opens in the browser, the messages they forward, and their images,
// each mention of the user marked. Claude sees none of it until the user brings Claude in; once in, a line marks where
// the messages Claude has not been given start. Open in Slack opens the message's link in the browser, which hands it
// to the Slack app. `unread`: how many of the newest messages were unread when the conversation showed; the list starts
// at the first of them, then stays at the newest message unless the user scrolled up. Ignore <sender> (`onIgnore`)
// stops that sender's messages from opening tabs and ends this one.
export function SlackView({ thread, messages, unread, onIgnore }: { thread: SlackThread; messages: SlackMessage[]; unread: number; onIgnore: () => void }) {
  const list = useRef<HTMLOListElement>(null);
  const line = thread.agent_item === null ? null : unseenFrom(messages, thread.seen_ts);
  const firstUnread = unread > 0 ? messages.length - unread : -1;
  const scroll = useSlackScroll(list, thread.id, unread > 0, [messages.length, line]);
  const sender = senderToIgnore(thread, messages);
  return (
    <>
      <p className="slack-about muted">
        <a href={thread.permalink} onClick={(e) => (e.preventDefault(), openLink(thread.permalink, true))}>
          Open in Slack
        </a>
        {sender && (
          <button className="slack-ignore" title={`Open no tab for messages from ${sender}, and end this one`} onClick={onIgnore}>
            Ignore {sender}
          </button>
        )}
      </p>
      <ol className="chat-messages slack-messages" ref={list} {...scroll}>
        {messages.map((m, i) => (
          <Fragment key={m.ts}>
            {line === i && <UnseenLine />}
            <li className="chat-line" data-mention={m.mention} data-first-unread={i === firstUnread || undefined}>
              <div className="chat-meta">
                <span className="chat-name">{m.name}</span> <time>{slackTime(m.ts)}</time>
              </div>
              {m.text && (
                <div className="chat-text slack-text">
                  <SlackText text={m.text} />
                </div>
              )}
              {m.forwarded.map((f, n) => (
                <ForwardedMessage key={n} message={f} forwardedAt={m.ts} />
              ))}
              <SlackImages thread={thread.id} files={m.files} />
            </li>
          </Fragment>
        ))}
        {line === messages.length && <UnseenLine />}
      </ol>
    </>
  );
}

const UnseenLine = () => (
  <li className="slack-unseen" role="separator">
    claude unseen from this point
  </li>
);
