import { Fragment, type ReactNode } from "react";
import { openLink } from "../util";
import { type CustomEmoji, emojiFor, SHORTCODE, useCustomEmoji } from "./emoji";
import { SlackEmoji } from "./SlackEmoji";

// Characters that end a sentence or close a quote or bracket around a link, rather than belong to its address.
const TRAILING = /[.,;:!?'"”’)\]}>]+$/;

// Code blocks and code spans, inside which `:name:` stays text.
const CODE = /```[\s\S]*?```|`[^`\n]+`/g;

// Slack text as React text with each http(s) address as a link that opens in the browser, and each `:name:` outside
// code that Slack knows as its emoji. Everything else stays text, so nothing in it is read as HTML.
export function SlackText({ text }: { text: string }) {
  const custom = useCustomEmoji();
  return <>{pieces(text).map((p, i) => (p.url ? <SlackLink key={i} url={p.url} /> : <Fragment key={i}>{withEmoji(p.text, custom)}</Fragment>))}</>;
}

const SlackLink = ({ url }: { url: string }) => (
  <a href={url} onClick={(e) => (e.preventDefault(), openLink(url, true))}>
    {url}
  </a>
);

// `text` with each `:name:` outside code that the table or the workspace has as its emoji; an unknown one stays text.
export function withEmoji(text: string, custom: CustomEmoji): ReactNode[] {
  const out: ReactNode[] = [];
  let at = 0;
  const code = [...text.matchAll(CODE)].map((m) => [m.index, m.index + m[0].length]);
  for (const match of text.matchAll(SHORTCODE)) {
    const emoji = emojiFor(match[1], custom);
    if (!emoji || code.some(([from, to]) => match.index >= from && match.index < to)) continue;
    if (match.index > at) out.push(text.slice(at, match.index));
    out.push(<SlackEmoji key={match.index} name={match[1]} emoji={emoji} />);
    at = match.index + match[0].length;
  }
  if (at < text.length) out.push(text.slice(at));
  return out;
}

type Piece = { text: string; url?: string };

// `text` cut into plain runs and addresses, with closing punctuation left out of each address.
export function pieces(text: string): Piece[] {
  const out: Piece[] = [];
  let at = 0;
  for (const match of text.matchAll(/https?:\/\/\S+/g)) {
    const url = match[0].replace(TRAILING, "");
    if (url.endsWith("//")) continue; // only punctuation followed the scheme
    if (match.index > at) out.push({ text: text.slice(at, match.index) });
    out.push({ text: url, url });
    at = match.index + url.length;
  }
  if (at < text.length) out.push({ text: text.slice(at) });
  return out;
}
