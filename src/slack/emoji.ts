import { useEffect, useState } from "react";
import shortcodes from "emojibase-data/en/shortcodes/iamcal.json";
import { invoke } from "../transport";

// A Slack emoji as it shows: a character for a standard one, an image for one of the workspace's own.
export type Emoji = { char: string } | { url: string };

// The workspace's custom emoji (slack/emoji.rs `custom`): each name with its image's address, or `alias:name` for
// another name of a standard emoji.
export type CustomEmoji = Record<string, string>;

// Slack's shortcode table (iamcal's, which Slack uses): each name with the emoji's code points, as hex joined by "-".
let table: Map<string, string> | null = null;
function hexFor(name: string): string | undefined {
  table ??= new Map(Object.entries(shortcodes).flatMap(([hex, names]) => [names].flat().map((n) => [n, hex] as const)));
  return table.get(name);
}

// The Fitzpatrick modifiers, U+1F3FB to U+1F3FF, for Slack's skin-tone-2 to skin-tone-6.
const TONES: Record<string, number> = { "skin-tone-2": 0x1f3fb, "skin-tone-3": 0x1f3fc, "skin-tone-4": 0x1f3fd, "skin-tone-5": 0x1f3fe, "skin-tone-6": 0x1f3ff };

// The emoji Slack shows for `name`, written without colons and with an optional `::skin-tone-N` after it, as Slack
// names reactions; null when neither the table nor the workspace has it.
export function emojiFor(name: string, custom: CustomEmoji): Emoji | null {
  const [base, tone] = name.split("::");
  const own = custom[base];
  if (own && !own.startsWith("alias:")) return { url: own };
  const hex = hexFor(own ? own.slice("alias:".length) : base);
  return hex ? { char: charFor(hex, TONES[tone]) } : null;
}

// The emoji with code points `hex`, with the skin-tone modifier `tone` after its first when given.
function charFor(hex: string, tone: number | undefined): string {
  const points = hex.split("-").map((h) => parseInt(h, 16));
  if (tone) points.splice(1, 0, tone);
  else if (points.length === 1) points.push(0xfe0f); // shown as an emoji, not as a text symbol
  return String.fromCodePoint(...points);
}

// `:name:` or `:name::skin-tone-N:` in Slack text.
export const SHORTCODE = /:([\w+'-]+(?:::skin-tone-[2-6])?):/g;

// The custom emoji, fetched once a session; none until they come, or when they cannot be fetched. An empty answer,
// as when signed out, is asked for again by the next view that shows Slack text.
let fetched: Promise<CustomEmoji> | null = null;
export function useCustomEmoji(): CustomEmoji {
  const [custom, setCustom] = useState<CustomEmoji>({});
  useEffect(() => {
    let live = true;
    fetched ??= invoke<CustomEmoji>("slack_custom_emoji").then((c) => c ?? {}, () => ({}));
    void fetched.then((c) => {
      if (Object.keys(c).length === 0) fetched = null;
      if (live) setCustom(c);
    });
    return () => void (live = false);
  }, []);
  return custom;
}
