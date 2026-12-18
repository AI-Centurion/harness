import { Fragment, useEffect, useRef } from "react";
import { hhmm } from "../chat/format";
import { type ChatProject } from "../chat/types";
import { type SlackMessage, type SlackThread } from "./types";

// A Slack conversation, read only: where replies go, the projects the Slack triager picked, and the messages as plain
// text (other people's words: no links, no pictures), each mention of the user marked. Claude sees none of it until the
// user brings Claude in; once in, a line marks where the messages Claude has not been given start.
export function SlackView({ thread, messages, projects }: { thread: SlackThread; messages: SlackMessage[]; projects: ChatProject[] }) {
  const list = useRef<HTMLOListElement>(null);
  useEffect(() => void list.current?.scrollTo?.(0, list.current.scrollHeight), [messages.length]);
  const line = thread.agent_item === null ? null : unseenFrom(messages, thread.seen_ts);
  return (
    <>
      <p className="slack-about muted">
        Replies go to {thread.reply_to === "channel" ? `the channel, ${thread.channel_name}` : "the thread"}. {about(thread, projects)}{" "}
        <a href={thread.permalink} target="_blank" rel="noreferrer">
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
              <div className="chat-text slack-text">{m.text}</div>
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

// The index of the first message Claude has not been given: the first after `seenTs`, every one when it has none. Slack's
// ts sort as text.
export function unseenFrom(messages: SlackMessage[], seenTs: string | null) {
  if (seenTs === null) return 0;
  const i = messages.findIndex((m) => m.ts > seenTs);
  return i < 0 ? messages.length : i;
}
