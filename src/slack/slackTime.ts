import { hhmm } from "../chat/format";
import { day } from "../sharing";

const date = (ts: string) => new Date(Number(ts) * 1000);

// The local time of a Slack ts (seconds since 1970), as 10:48.
export const slackTime = (ts: string) => hhmm(date(ts).toISOString());

// The local time of `ts`, after its day when that is not the day of `other`: 10:48, or 3 Dec 10:48.
export function slackTimeBeside(ts: string, other: string) {
  const sameDay = date(ts).toDateString() === date(other).toDateString();
  return sameDay ? slackTime(ts) : `${day(date(ts).toISOString())} ${slackTime(ts)}`;
}
