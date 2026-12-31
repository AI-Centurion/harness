// A Slack conversation that called on the user, open as a Collaborate tab (db/slack.rs). `reply_to`: where the user's
// replies go, which the Slack triager picked; a mention in a thread always goes to the thread. `triaged`: the triager
// has answered (or failed, with `triage_error`). `projects`: the ids it picked, most relevant first. `agent_item`: the
// conversation the user brought Claude in as, while it runs; `seen_ts`: the newest message Claude has been given.
// `mention_only`: the triager found the projects from the mentions alone, so Claude is given only those. `mentions`:
// how many messages call on the user. `read_ts`: how far the user has read it, the later of Slack's own marker and the
// newest message they have had open in Harness; null while Slack gives no marker.
export type SlackThread = {
  id: number;
  channel: string;
  channel_name: string;
  thread_ts: string;
  reply_to: "thread" | "channel";
  in_thread: boolean;
  direct: boolean;
  permalink: string;
  triaged: boolean;
  triage_error: string | null;
  unread: number;
  projects: string[];
  agent_item: number | null;
  seen_ts: string | null;
  mention_only: boolean;
  mentions: number;
  read_ts: string | null;
};

// A project a Slack conversation can be about, as its projects' dialog lists it: archived ones too, which the triager
// may also pick.
export type SlackProject = { id: string; name: string; archived: boolean };

// `mention`: the message calls on the user. `files`: the images attached to it. `forwarded`: the messages it forwards.
export type SlackMessage = { ts: string; user: string; name: string; text: string; mention: boolean; files: SlackFile[]; forwarded: ForwardedSlackMessage[] };

// A message someone forwarded: `ts` is when its author wrote it, `source` where, such as "Thread in #general"; both
// are empty when Slack does not say.
export type ForwardedSlackMessage = { author: string; ts: string; source: string; text: string };

// An image attached to a Slack message; `slack_image` downloads it with the user's sign-in.
export type SlackFile = { id: string; name: string; mimetype: string; url: string };
