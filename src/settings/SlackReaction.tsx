import { type ReactNode, useEffect, useState } from "react";
import { invoke, isRemote } from "../transport";
import { emojiFor, useCustomEmoji } from "../slack/emoji";
import { SlackEmoji } from "../slack/SlackEmoji";
import { HelpTip } from "../HelpTip";
import { HELP_LINKS } from "../helpLinks";

// The emoji that pulls a Slack thread into Harness when the user reacts with it to one of the thread's messages.
// Saved when the field loses focus or on Enter; the back end keeps the name without colons. Below it, how many
// messages already carry the emoji, so the user can pick one nobody uses. The emoji shows as Slack shows it, beside the
// field (left out of the field's name) and in the text, where Slack knows it.
export function SlackReaction({ emoji, save }: { emoji: string; save: (typed: string) => void }) {
  const shown = useShownEmoji(emoji);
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
          <span aria-hidden="true">{shown}</span>
        </label>
        <HelpTip about="Reaction emoji" id="slack-reaction-help" links={[HELP_LINKS.slackReactions]}>
          <p>
            React to a message with {shown} and Harness opens a Collaborate tab for its thread at its next check, even when
            no one mentions you.
          </p>
          <p>Pick an emoji nobody uses, so only your reactions pull in threads.</p>
        </HelpTip>
      </div>
      {uses !== null && <p className="muted">{usesText(shown, uses)}</p>}
    </>
  );
}

// `name` as Slack shows it, or as `:name:` when Slack has no such emoji.
function useShownEmoji(name: string): ReactNode {
  const found = emojiFor(name, useCustomEmoji());
  return found ? <SlackEmoji name={name} emoji={found} /> : `:${name}:`;
}

// How popular the emoji already is, from Slack search, which only sees the conversations the user is in.
function usesText(emoji: ReactNode, uses: number): ReactNode {
  if (uses === 0) return <>No message you can see in Slack has a {emoji} reaction yet.</>;
  const messages = uses === 1 ? "1 message" : `${uses.toLocaleString("en-US")} messages`;
  return (
    <>
      {messages} you can see in Slack already have a {emoji} reaction.
    </>
  );
}
