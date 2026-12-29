import { Fragment, useRef } from "react";
import { openLink } from "../util";
import { ForwardedMessage } from "./ForwardedMessage";
import { SlackImages } from "./SlackImages";
import { SlackText } from "./SlackText";
import { senderToMute } from "./senderToMute";
import { slackTime } from "./slackTime";
import { type SlackMessage, type SlackThread } from "./types";
import { unseenFrom } from "./unseen";
import { useSlackScroll } from "./useSlackScroll";

// A Slack conversation: an Open in Slack link and the messages as plain text (other
// people's words: no pictures and no HTML) with each web address a link that opens in the browser, the messages they forward, and their images,
// each mention of the user marked. Claude sees none of it until the user brings Claude in; once in, a line marks where
// the messages Claude has not been given start. Open in Slack opens the message's link in the browser, which hands it
// to the Slack app. `firstUnreadTs`: the first message that was unread when the conversation showed (undefined until
// known); the list starts there, or at the newest message when there is none, then stays at the newest message unless
// the user scrolled up. Mute <sender> (`onMute`) stops that sender's messages from opening tabs and ends this one.
export function SlackView({ thread, messages, firstUnreadTs, onMute }: { thread: SlackThread; messages: SlackMessage[]; firstUnreadTs: string | null | undefined; onMute: () => void }) {
  const list = useRef<HTMLOListElement>(null);
  const line = thread.agent_item === null ? null : unseenFrom(messages, thread.seen_ts);
  const scroll = useSlackScroll(list, thread.id, Boolean(firstUnreadTs), [messages.length, line]);
  const sender = senderToMute(thread, messages);
  return (
    <>
      <p className="slack-about muted">
        <a href={thread.permalink} onClick={(e) => (e.preventDefault(), openLink(thread.permalink, true))}>
          Open in Slack
        </a>
        {sender && (
          <button className="slack-mute" title={`Open no tab for messages from ${sender}, and end this one`} onClick={onMute}>
            Mute {sender}
          </button>
        )}
      </p>
      <ol className="chat-messages slack-messages" ref={list} {...scroll}>
        {messages.map((m, i) => (
          <Fragment key={m.ts}>
            {line === i && <UnseenLine />}
            <li className="chat-line" data-mention={m.mention} data-first-unread={m.ts === firstUnreadTs || undefined}>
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
