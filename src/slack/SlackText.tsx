import { openLink } from "../util";

// Characters that end a sentence or close a quote or bracket around a link, rather than belong to its address.
const TRAILING = /[.,;:!?'"”’)\]}>]+$/;

// Slack text as React text with each http(s) address as a link that opens in the browser. Everything else stays
// text, so nothing in it is read as HTML.
export function SlackText({ text }: { text: string }) {
  return <>{pieces(text).map((p, i) => (p.url ? <SlackLink key={i} url={p.url} /> : p.text))}</>;
}

const SlackLink = ({ url }: { url: string }) => (
  <a href={url} onClick={(e) => (e.preventDefault(), openLink(url, true))}>
    {url}
  </a>
);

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
