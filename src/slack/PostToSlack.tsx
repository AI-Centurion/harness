import { useEffect, useState } from "react";
import { invoke } from "../transport";
import { type SlackThread } from "./types";

// The Slack conversation whose Claude is the conversation `item`, when there is one; asked only for `item` given.
export function useSlackThreadOf(item: number | undefined) {
  const [thread, setThread] = useState<SlackThread | null>(null);
  useEffect(() => {
    setThread(null);
    if (item === undefined) return;
    let live = true;
    invoke<SlackThread[]>("slack_threads").then((threads) => live && setThread(threads?.find((t) => t.agent_item === item) ?? null), () => {});
    return () => void (live = false);
  }, [item]);
  return thread;
}

// Posts one of Claude's replies to the Slack conversation as the user, where its replies go; Claude never posts itself.
export function PostToSlack({ thread, text }: { thread: SlackThread; text: string }) {
  const [state, setState] = useState<"idle" | "posting" | "posted">("idle");
  const [error, setError] = useState<string | null>(null);
  async function post() {
    setState("posting");
    setError(null);
    try {
      await invoke("slack_post_reply", { id: thread.id, text, images: [] });
      setState("posted");
    } catch (e) {
      setError(String(e));
      setState("idle");
    }
  }
  return (
    <div className="post-to-slack">
      <button className="close" disabled={state !== "idle"} onClick={post}>
        {state === "posting" ? "Posting…" : state === "posted" ? "Posted to Slack" : "Post to Slack"}
      </button>
      {error && (
        <span className="error" role="alert">
          {error}
        </span>
      )}
    </div>
  );
}
