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

// Posts its block's text, as it is, as the user, where the Slack thread's replies go (src-tauri/src/slack/agent.rs
// `send`); only inside a Slack thread Claude's log. Sent stays disabled; an error shows with a Retry.
export function SendToSlackButton({ text }: { text: string }) {
  const reply = useContext(SlackReplyContext);
  const key = reply && `${reply.conversationId}\n${text}`;
  const stateOf = (k: string | null): State => (k === null ? "idle" : sent.has(k) ? "sent" : sends.has(k) ? "sending" : "idle");
  const [state, setState] = useState<State>(() => stateOf(key));
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    setState(stateOf(key));
    const send = key && sends.get(key);
    if (!send) return;
    let live = true;
    send.then(() => live && setState("sent"), (e) => live && (setState("idle"), setError(String(e))));
    return () => void (live = false);
  }, [key]);
  if (!reply || !key) return null;

  function send() {
    const k = key!;
    const posted = invoke("send_to_slack", { conversationId: reply!.conversationId, text });
    sends.set(k, posted);
    posted.then(() => sent.add(k), () => sends.delete(k));
    setError(null);
    setState("sending");
    posted.then(() => setState("sent"), (e) => (setState("idle"), setError(String(e))));
  }

  return (
    <div className="slack-send">
      {error && <span className="error">{error}</span>}
      <button disabled={state !== "idle"} onClick={send} title={`Post this as you to ${reply.where}`}>
        {state === "sending" ? "Sending…" : state === "sent" ? "Sent" : error ? "Retry" : "Send to Slack"}
      </button>
    </div>
  );
}
