import { QUEUE_LINK } from "../util";

// The local time of an ISO timestamp, as 10:48; empty when it is not one.
export function hhmm(iso: string) {
  const d = new Date(iso);
  const pad = (n: number) => String(n).padStart(2, "0");
  return Number.isNaN(d.getTime()) ? "" : `${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

// Whether a chat line asks something: its text, less any code, ends with a question mark.
export const looksLikeQuestion = (text: string) => text.replace(/```[\s\S]*?```|`[^`\n]*`/g, "").trim().endsWith("?");

// "1 vote", "2 votes".
export const votes = (n: number) => `${n} ${n === 1 ? "vote" : "votes"}`;

// `text` with each queue item number (T103) outside code made a link to the item.
export function withQueueLinks(text: string) {
  return text
    .split(/(```[\s\S]*?```|`[^`\n]*`)/)
    .map((part, i) => (i % 2 ? part : part.replace(/(?<![\w[/])T(\d+)(?![\w\]])/g, `[T$1](${QUEUE_LINK}$1)`)))
    .join("");
}
