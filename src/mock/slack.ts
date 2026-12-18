// The Slack commands: busy-queue starts signed in to a workspace with two open Slack conversations, the other scenarios
// signed out with none. Signing in answers at once, as if the user allowed Harness on Slack's page.
import type { SlackStatus } from "../settings/SlackSettings";
import type { SlackMessage, SlackThread } from "../slack/types";

export const SLACK_WORKSPACE = { team_id: "T0ACME", team: "Acme", url: "https://acme.slack.com/", user_id: "U0ME", user: "me", expires_at: 0 };

const thread = (over: Partial<SlackThread>): SlackThread => ({ id: 1, channel: "C1", channel_name: "#billing", thread_ts: "1765900000.000100", reply_to: "thread", in_thread: true, direct: false, permalink: "https://acme.slack.com/archives/C1/p1765900000000100", triaged: true, triage_error: null, unread: 0, projects: [], ...over });

export const SLACK_THREADS: SlackThread[] = [
  thread({ unread: 2, projects: ["api"] }),
  thread({ id: 2, channel: "D2", channel_name: "DM with ann", thread_ts: "1765903600.000200", reply_to: "channel", in_thread: false, direct: true, permalink: "https://acme.slack.com/archives/D2/p1765903600000200", triaged: false }),
];

const SLACK_MESSAGES: Record<number, SlackMessage[]> = {
  1: [
    { ts: "1765900000.000100", user: "U1", name: "ann", text: "Invoices for December went out twice for some customers.", mention: false },
    { ts: "1765900060.000200", user: "U2", name: "bob", text: "@me can you check the billing retry job?\nIt ran at 02:00 and again at 02:05.", mention: true },
    { ts: "1765900120.000300", user: "U1", name: "ann", text: "Here's the list: https://acme.example/invoices", mention: false },
  ],
  2: [{ ts: "1765903600.000200", user: "U1", name: "ann", text: "Have you got a minute for the launch checklist?", mention: true }],
};

export function slackAnswers(signedIn: boolean) {
  let threads = signedIn ? SLACK_THREADS.map((t) => ({ ...t })) : [];
  const find = (a: Record<string, unknown>) => threads.find((t) => t.id === a.id);
  let status: SlackStatus = signedIn ? { workspace: SLACK_WORKSPACE, mentions: true } : { workspace: null, mentions: false };
  return {
    slack_status: () => status,
    slack_sign_in: () => (status = { workspace: SLACK_WORKSPACE, mentions: true }),
    slack_cancel_sign_in: () => null,
    slack_sign_out: () => (status = { workspace: null, mentions: false }),
    set_slack_mentions: (a: Record<string, unknown>) => void (status = { ...status, mentions: a.on as boolean }),
    slack_threads: () => threads,
    slack_thread_messages: (a: Record<string, unknown>) => (find(a) ? SLACK_MESSAGES[a.id as number] : []),
    read_slack_thread: (a: Record<string, unknown>) => void (threads = threads.map((t) => (t.id === a.id ? { ...t, unread: 0 } : t))),
    end_slack_thread: (a: Record<string, unknown>) => void (threads = threads.filter((t) => t.id !== a.id)),
  };
}
