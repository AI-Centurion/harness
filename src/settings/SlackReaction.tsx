import { useEffect, useState } from "react";
import { invoke, isRemote } from "../transport";

// The emoji that pulls a Slack thread into Harness when the user reacts with it to one of the thread's messages.
// Saved when the field loses focus or on Enter; the back end keeps the name without colons. Below it, how many
// messages already carry the emoji, so the user can pick one nobody uses.
export function SlackReaction({ emoji, save }: { emoji: string; save: (typed: string) => void }) {
  const [typed, setTyped] = useState(emoji);
  const [uses, setUses] = useState<number | null>(null);
  useEffect(() => setTyped(emoji), [emoji]);
  useEffect(() => {
    setUses(null);
    void invoke<number>("slack_reaction_uses", { emoji }).then((n) => typeof n === "number" && setUses(n), () => {});
  }, [emoji]);
  return (
    <>
      <div className="settings-row">
        <label>
          Reaction emoji{" "}
          <input
            aria-describedby="slack-reaction-help"
            autoComplete="off"
            spellCheck={false}
            disabled={isRemote}
            value={typed}
            onChange={(e) => setTyped(e.target.value)}
            onBlur={() => typed !== emoji && save(typed)}
            onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
          />
        </label>
      </div>
      {uses !== null && <p className="muted">{usesText(emoji, uses)}</p>}
      <p id="slack-reaction-help" className="muted">
        React to a message with :{emoji}: and Harness opens a Collaborate tab for its thread at its next check, even when
        no one mentions you.
      </p>
    </>
  );
}

// How popular the emoji already is, from Slack search, which only sees the conversations the user is in.
function usesText(emoji: string, uses: number): string {
  if (uses === 0) return `No message you can see in Slack has a :${emoji}: reaction yet.`;
  const messages = uses === 1 ? "1 message" : `${uses.toLocaleString("en-US")} messages`;
  return `${messages} you can see in Slack already have a :${emoji}: reaction. Pick an emoji nobody uses, so only your reactions pull in threads.`;
}
