import { Fragment, useEffect, useRef } from "react";
import { hhmm } from "../chat/format";
import { type ChatProject } from "../chat/types";
import { openLink } from "../util";
import { channelName, conversationName } from "./channelName";
import { SlackImages } from "./SlackImages";
import { SlackText } from "./SlackText";
import { type SlackMessage, type SlackThread } from "./types";
import { unseenFrom } from "./unseen";

// A Slack conversation: where replies go, the projects the Slack triager picked, and the messages as plain text (other
// people's words: no pictures and no HTML) with each web address a link that opens in the browser, and their images,
// each mention of the user marked. Claude sees none of it until the user brings Claude in; once in, a line marks where
// the messages Claude has not been given start. Open in Slack opens the message's link in the browser, which hands it
// to the Slack app.
export function SlackView({ thread, messages, projects }: { thread: SlackThread; messages: SlackMessage[]; projects: ChatProject[] }) {
  const list = useRef<HTMLOListElement>(null);
  useEffect(() => void list.current?.scrollTo?.(0, list.current.scrollHeight), [messages.length]);
  const line = thread.agent_item === null ? null : unseenFrom(messages, thread.seen_ts);
  return (
    <>
      <p className="slack-about muted">
        Replies go to {thread.reply_to !== "channel" ? "the thread" : thread.direct ? conversationName(thread) : `the channel, ${channelName(thread)}`}. {about(thread, projects)}{" "}
        <a href={thread.permalink} onClick={(e) => (e.preventDefault(), openLink(thread.permalink, true))}>
          Open in Slack
        </a>
      </p>
      <ol className="chat-messages slack-messages" ref={list}>
        {messages.map((m, i) => (
          <Fragment key={m.ts}>
            {line === i && <UnseenLine />}
            <li className="chat-line" data-mention={m.mention}>
              <div className="chat-meta">
                <span className="chat-name">{m.name}</span> <time>{hhmm(slackTime(m.ts))}</time>
              </div>
              {m.text && (
                <div className="chat-text slack-text">
                  <SlackText text={m.text} />
                </div>
              )}
              <SlackImages thread={thread.id} files={m.files} />
            </li>
          </Fragment>
        ))}
        {line === messages.length && <UnseenLine />}
      </ol>
    </>
  );
}

// What the triager made of it: still at work, why it failed, or the projects it picked.
function about(thread: SlackThread, projects: ChatProject[]) {
  if (!thread.triaged) return "Finding its projects…";
  if (thread.triage_error) return `Its projects could not be found: ${thread.triage_error}`;
  const names = thread.projects.map((id) => projects.find((p) => p.id === id)?.name).filter(Boolean);
  return names.length ? `Projects: ${names.join(", ")}.` : "No project matches it.";
}

// A Slack ts, seconds since 1970, as the ISO time `hhmm` reads.
const slackTime = (ts: string) => new Date(Number(ts) * 1000).toISOString();

const UnseenLine = () => (
  <li className="slack-unseen" role="separator">
    claude unseen from this point
  </li>
);
