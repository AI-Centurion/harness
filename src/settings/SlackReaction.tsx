import { useEffect, useState } from "react";
import { isRemote } from "../transport";

// The emoji that pulls a Slack thread into Harness when the user reacts with it to one of the thread's messages.
// Saved when the field loses focus or on Enter; the back end keeps the name without colons.
export function SlackReaction({ emoji, save }: { emoji: string; save: (typed: string) => void }) {
  const [typed, setTyped] = useState(emoji);
  useEffect(() => setTyped(emoji), [emoji]);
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
      <p id="slack-reaction-help" className="muted">
        React to a message with :{emoji}: and Harness opens a Collaborate tab for its thread at its next check, even when
        no one mentions you.
      </p>
    </>
  );
}
