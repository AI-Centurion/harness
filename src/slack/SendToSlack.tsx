import { createContext, useContext, useEffect, useState } from "react";
import { invoke } from "../transport";

// The Slack thread whose Claude a log shows: its conversation's queue item, and where the thread's replies go, as
// "#billing" or "the thread in #billing". Null in every other log, whose blocks have no Send to Slack button.
export type SlackReply = { conversationId: number; where: string };
export const SlackReplyContext = createContext<SlackReply | null>(null);

// Sends started this page, by conversation and text: kept after a send succeeds, dropped when it fails. A block that
// renders again, or mounts again after a scroll, finds its send here, so it can't be sent twice.
const sends = new Map<string, Promise<unknown>>();
const sent = new Set<string>();

type State = "idle" | "sending" | "sent";
const stateOf = (key: string | null): State => (key === null ? "idle" : sent.has(key) ? "sent" : sends.has(key) ? "sending" : "idle");

// The button's words: what it is doing, or what pressing it does.
function labelButton(state: State, failed: boolean) {
  if (state === "sending") return "Sending…";
  if (state === "sent") return "Sent";
  return failed ? "Retry" : "Send to Slack";
}

// Posts its block's text, as it is, as the user, where the Slack thread's replies go (src-tauri/src/slack/agent.rs
// `send`); only inside a Slack thread Claude's log. Sent stays disabled; an error shows with a Retry.
export function SendToSlackButton({ text }: { text: string }) {
  const reply = useContext(SlackReplyContext);
  const key = reply && `${reply.conversationId}\n${text}`;
  const [state, setState] = useState<State>(() => stateOf(key));
  const [error, setError] = useState<string | null>(null);
  // Counts presses of Send, so the effect follows each new post.
  const [tries, setTries] = useState(0);
  // Shows how `posting` ends, until the returned function is called.
  function follow(posting: Promise<unknown>) {
    let live = true;
    posting.then(() => live && setState("sent"), (e) => live && (setState("idle"), setError(String(e))));
    return () => void (live = false);
  }
  useEffect(() => {
    setState(stateOf(key));
    const posting = key && sends.get(key);
    return posting ? follow(posting) : undefined;
  }, [key, tries]);
  if (!reply || !key) return null;

  function send(conversationId: number, key: string) {
    const posting = invoke("send_to_slack", { conversationId, text });
    sends.set(key, posting);
    posting.then(() => sent.add(key), () => sends.delete(key));
    setError(null);
    setTries((n) => n + 1);
  }

  return (
    <div className="slack-send">
      {error && <span className="error">{error}</span>}
      <button disabled={state !== "idle"} onClick={() => send(reply.conversationId, key)} title={`Post this as you to ${reply.where}`}>
        {labelButton(state, error !== null)}
      </button>
    </div>
  );
}
