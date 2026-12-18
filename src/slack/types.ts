// A Slack conversation that called on the user, open as a Collaborate tab (db/slack.rs). `reply_to`: where the user's
// replies go, which the Slack triager picked; a mention in a thread always goes to the thread. `triaged`: the triager
// has answered (or failed, with `triage_error`). `projects`: the ids it picked, most relevant first.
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
};

// `mention`: the message calls on the user.
export type SlackMessage = { ts: string; user: string; name: string; text: string; mention: boolean };
