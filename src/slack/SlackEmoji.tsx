import type { Emoji } from "./emoji";

// An emoji found for `name` (written without colons): its character, or its image at the height of the line.
export function SlackEmoji({ name, emoji }: { name: string; emoji: Emoji }) {
  if ("char" in emoji) return <span title={`:${name}:`}>{emoji.char}</span>;
  return <img className="slack-emoji" src={emoji.url} alt={`:${name}:`} title={`:${name}:`} />;
}
