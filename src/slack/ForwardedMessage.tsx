import { SlackText } from "./SlackText";
import { slackTimeBeside } from "./slackTime";
import { type ForwardedSlackMessage } from "./types";

// A forwarded message, as a card in the message that forwards it, sent at the Slack ts `forwardedAt`: its author, when
// and where they wrote it, and its text.
export function ForwardedMessage({ message, forwardedAt }: { message: ForwardedSlackMessage; forwardedAt: string }) {
  return (
    <blockquote className="slack-forwarded" aria-label={`Forwarded message from ${message.author}`}>
      <div className="chat-meta">
        <span className="chat-name">{message.author}</span> {message.ts && <time>{slackTimeBeside(message.ts, forwardedAt)}</time>}
      </div>
      {message.source && <div className="slack-forwarded-source muted">{message.source}</div>}
      {message.text && (
        <div className="chat-text slack-text">
          <SlackText text={message.text} />
        </div>
      )}
    </blockquote>
  );
}
