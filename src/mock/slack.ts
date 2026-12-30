// The Slack commands: busy-queue starts signed in to a workspace with four open Slack conversations, the other scenarios
// signed out with none. Signing in answers at once, as if the user allowed Harness on Slack's page, and Learn my voice
// at once with a made-up guide. Bringing Claude into a conversation makes the busy queue's invoice-rounding conversation
// its Claude, which has then seen every message. The busy queue's sign-in is from before Send to Slack, so it needs
// signing in again; until then Send to Slack and the reply box fail as the Mac would. After it, Send to Slack answers
// after a second and the reply box at once, adding the reply to its conversation. The message images show from fixtures
// either way. The workspace has one custom emoji, the default reaction :reindeer-harness:. Google Calendar is a muted
// sender; Mute on a tab adds the sender the tab names and ends the tab.
import type { SlackStatus } from "../settings/SlackSettings";
import type { MutedSender } from "../settings/SlackMutedSenders";
import type { SlackVoice } from "../settings/SlackVoice";
import type { SlackMessage, SlackThread } from "../slack/types";
import { senderToMute } from "../slack/senderToMute";
import type { Entry } from "../log/types";

export const SLACK_WORKSPACE = { team_id: "T0ACME", team: "Acme", url: "https://acme.slack.com/", user_id: "U0ME", user: "me", expires_at: 0 };

// A chart of invoices sent per hour, the double run at 02:00 standing out, as Slack would send a screenshot.
const CHART = `data:image/svg+xml,${encodeURIComponent(
  `<svg xmlns="http://www.w3.org/2000/svg" width="320" height="160" viewBox="0 0 320 160"><rect width="320" height="160" fill="#f4f4f5"/><g fill="#6366f1"><rect x="30" y="110" width="30" height="30"/><rect x="80" y="30" width="30" height="110" fill="#ef4444"/><rect x="130" y="105" width="30" height="35"/><rect x="180" y="112" width="30" height="28"/><rect x="230" y="108" width="30" height="32"/></g><text x="20" y="24" font-family="sans-serif" font-size="14" fill="#27272a">Invoices sent per hour</text></svg>`,
)}`;
// The workspace's custom emoji: a reindeer's head with antlers, as Slack would serve the image.
const REINDEER = `data:image/svg+xml,${encodeURIComponent(
  `<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 64 64"><g stroke="#92400e" stroke-width="4" stroke-linecap="round" fill="none"><path d="M22 26 14 8M18 16 8 14M42 26l8-18M46 16l10-2"/></g><ellipse cx="32" cy="38" rx="14" ry="18" fill="#b45309"/><circle cx="32" cy="52" r="6" fill="#ef4444"/><circle cx="26" cy="34" r="2.5" fill="#1c1917"/><circle cx="38" cy="34" r="2.5" fill="#1c1917"/></svg>`,
)}`;
const CUSTOM_EMOJI = { "reindeer-harness": REINDEER, harness: "alias:reindeer-harness" };
const CHART_FILE = { id: "F0CHART", name: "invoices-per-hour.png", mimetype: "image/png", url: "https://files.slack.com/files-pri/T0ACME-F0CHART/invoices-per-hour.png" };

const thread = (over: Partial<SlackThread>): SlackThread => ({ id: 1, channel: "C1", channel_name: "#billing", thread_ts: "1765900000.000100", reply_to: "thread", in_thread: true, direct: false, permalink: "https://acme.slack.com/archives/C1/p1765900000000100", triaged: true, triage_error: null, unread: 0, projects: [], agent_item: null, seen_ts: null, mention_only: false, mentions: 1, read_ts: null, ...over });

// The busy queue's invoice-rounding conversation (scenarios.ts), which stands in for a conversation's Claude.
const SLACK_CLAUDE = 117;
// The System project's Slack: launch conversation (system.ts), the #launch conversation's Claude, which asks the user.
const LAUNCH_CLAUDE = 300;
// The busy queue's long-design-talk conversation (scenarios.ts), the #design conversation's Claude, which is working.
const DESIGN_CLAUDE = 114;

// #billing is read in Slack up to bob's mention, so it opens at the two messages after it; ann's direct message is
// read past its newest message Harness holds, so it opens at the bottom; Slack gives #launch no marker, so it opens
// at the bottom.
export const SLACK_THREADS: SlackThread[] = [
  thread({ unread: 2, projects: ["api"], read_ts: "1765900060.000200" }),
  thread({ id: 2, channel: "D2", channel_name: "ann", thread_ts: "1765903600.000200", reply_to: "channel", in_thread: false, direct: true, permalink: "https://acme.slack.com/archives/D2/p1765903600000200", triaged: false, read_ts: "1765903720.000000" }),
  thread({ id: 3, channel: "C3", channel_name: "#launch", thread_ts: "1765907200.000300", permalink: "https://acme.slack.com/archives/C3/p1765907200000300", agent_item: LAUNCH_CLAUDE, seen_ts: "1765907200.000300" }),
];
// The mock's fourth tab, #design, whose Claude works and which has an unread message, so its dot is red until it is opened.
const DESIGN_THREAD = thread({ id: 4, channel: "C4", channel_name: "#design", thread_ts: "1765910800.000400", permalink: "https://acme.slack.com/archives/C4/p1765910800000400", unread: 1, agent_item: DESIGN_CLAUDE, seen_ts: "1765910800.000400" });

// A message from a channel's thread that ann forwards, with line breaks and an address too long for one line.
const FORWARDED = {
  author: "Bob Ray",
  ts: "1765886400.000100",
  source: "Thread in #launch",
  text: "All 200 pages are approved @me :fire:\nLet's take them live.\n\nThe list: https://acme.example/launch/pages/approved?reviewer=bob&status=approved&sort=updated&direction=descending",
};

const SLACK_MESSAGES: Record<number, SlackMessage[]> = {
  1: [
    { ts: "1765900000.000100", user: "U1", name: "ann", text: "Invoices for December went out twice for some customers.", mention: false, files: [], forwarded: [] },
    { ts: "1765900060.000200", user: "U2", name: "bob", text: "@me can you check the billing retry job? :eyes:\nIt ran at 02:00 and again at 02:05.", mention: true, files: [], forwarded: [] },
    { ts: "1765900120.000300", user: "U1", name: "ann", text: "Here's the list: https://acme.example/invoices", mention: false, files: [], forwarded: [] },
    { ts: "1765900180.000400", user: "U1", name: "ann", text: "", mention: false, files: [CHART_FILE], forwarded: [] },
  ],
  2: [
    { ts: "1765903600.000200", user: "U1", name: "ann", text: "Have you got a minute for the launch checklist? :+1::skin-tone-3: :reindeer-harness:", mention: true, files: [], forwarded: [] },
    { ts: "1765903660.000300", user: "U1", name: "ann", text: "", mention: true, files: [], forwarded: [FORWARDED] },
  ],
  3: [{ ts: "1765907200.000300", user: "U2", name: "bob", text: "@me is the launch post ready to go out?", mention: true, files: [], forwarded: [] }],
  4: [
    { ts: "1765910800.000400", user: "U1", name: "ann", text: "@me should the queue show finished items at the bottom?", mention: true, files: [], forwarded: [] },
    { ts: "1765910860.000500", user: "U2", name: "bob", text: "I'd keep them in a folded group.", mention: false, files: [], forwarded: [] },
  ],
};

// The log of SLACK_CLAUDE's conversation: Claude's reply in its own block, which Send to Slack posts.
export const SLACK_CLAUDE_LOG: Entry[] = [
  { key: "sc1:0", time: "2026-12-01T09:00:00Z", kind: "task", text: "I've read a Slack conversation in a thread in #billing and want your help with it." },
  { key: "sc2:0", time: "2026-12-01T09:00:30Z", kind: "text", text: "The retry job ran twice because its lock expired before the first run finished. A reply for the thread:\n\n```\nyep, the retry job ran twice: its lock ran out mid-run. fixing it now\n```" },
];

const LEARNED_VOICE: SlackVoice = {
  guide: "You write short, lower-case replies, one or two lines.\n\n- You skip greetings and sign-offs.\n- You answer first, then give the reason.\n\nExample: yep, merged it. the retry job was running twice",
  messages: 200,
  learned_at: 1765900000,
};

const SIGNED_OUT: SlackStatus = { workspace: null, mentions: false, needs_resign_in: false, reaction: "reindeer-harness", muted_senders: [] };
const GOOGLE_CALENDAR = { user_id: "U0CALENDAR", name: "Google Calendar" };

// `threads` with thread `id` changed by `over`, and Claude given every one of its `messages`.
function markSeen(threads: SlackThread[], id: number, messages: SlackMessage[], over: Partial<SlackThread>) {
  return threads.map((t) => (t.id === id ? { ...t, ...over, seen_ts: messages.at(-1)?.ts ?? null } : t));
}

// `t` with its `messages` read: nothing unread, and read to the newest while Slack gives it a marker (db/slack_read.rs).
function readToEnd(t: SlackThread, messages: SlackMessage[]): SlackThread {
  return { ...t, unread: 0, read_ts: t.read_ts && messages.reduce((latest, m) => (m.ts > latest ? m.ts : latest), t.read_ts) };
}

// The emoji's name in `typed`, as the back end keeps it (slack/store.rs `reaction_name`).
function reactionName(typed: string): string {
  return typed.trim().replace(/^:+|:+$/g, "").trim() || "reindeer-harness";
}

// `voice` with its guide set to `guide`, trimmed; no voice when `guide` is blank.
function replaceGuide(voice: SlackVoice | null, guide: string): SlackVoice | null {
  return guide.trim() ? { ...(voice ?? { messages: 0, learned_at: 0 }), guide: guide.trim() } : null;
}

// `messages` with the user's reply `text` after them, a second after the newest, as Slack would store it.
function withReply(messages: SlackMessage[], text: string): SlackMessage[] {
  const ts = `${Math.floor(Number(messages.at(-1)?.ts ?? 0)) + 1}.000000`;
  return [...messages, { ts, user: SLACK_WORKSPACE.user_id, name: SLACK_WORKSPACE.user, text: text.trim(), mention: false, files: [], forwarded: [] }];
}

// The sender of the tab `id` among `threads`, as Mute picks it, under a made-up user ID: the back end asks Slack
// for the real one.
export function senderOfTab(threads: SlackThread[], messages: Record<number, SlackMessage[]>, id: number): MutedSender {
  const thread = threads.find((t) => t.id === id);
  const name = thread && senderToMute(thread, messages[id] || []);
  if (!name) throw "No message here calls on you, so there is no sender to mute.";
  return { user_id: `U-${name}`, name };
}

const withMutedSender = (status: SlackStatus, sender: MutedSender): SlackStatus => ({ ...status, muted_senders: [...status.muted_senders, sender] });

const withoutMutedSender = (status: SlackStatus, userId: string): SlackStatus => ({ ...status, muted_senders: status.muted_senders.filter((s) => s.user_id !== userId) });

export function slackAnswers(signedIn: boolean) {
  let threads = signedIn ? [...SLACK_THREADS, DESIGN_THREAD].map((t) => ({ ...t })) : [];
  const find = (a: Record<string, unknown>) => threads.find((t) => t.id === a.id);
  const messages = { ...SLACK_MESSAGES };
  let voice: SlackVoice | null = null;
  const seeAll = (id: number, over: Partial<SlackThread>) => {
    threads = markSeen(threads, id, messages[id] ?? [], over);
    return threads.find((t) => t.id === id);
  };
  let status: SlackStatus = signedIn ? { ...SIGNED_OUT, workspace: SLACK_WORKSPACE, mentions: true, needs_resign_in: true, muted_senders: [GOOGLE_CALENDAR] } : SIGNED_OUT;
  return {
    slack_status: () => status,
    slack_sign_in: () => (status = { ...status, workspace: SLACK_WORKSPACE, mentions: true, needs_resign_in: false }),
    slack_cancel_sign_in: () => null,
    slack_sign_out: () => (status = { ...SIGNED_OUT, reaction: status.reaction }),
    mute_slack_sender: (a: Record<string, unknown>) => {
      status = withMutedSender(status, senderOfTab(threads, messages, a.id as number));
      threads = threads.filter((t) => t.id !== a.id);
    },
    unmute_slack_sender: (a: Record<string, unknown>) => (status = withoutMutedSender(status, a.userId as string)).muted_senders,
    set_slack_mentions: (a: Record<string, unknown>) => void (status = { ...status, mentions: a.on as boolean }),
    slack_reaction_uses: (a: Record<string, unknown>) => (a.emoji === "reindeer-harness" ? 0 : 16089),
    set_slack_reaction: (a: Record<string, unknown>) => (status = { ...status, reaction: reactionName(a.emoji as string) }).reaction,
    slack_custom_emoji: () => (status.workspace ? CUSTOM_EMOJI : {}),
    slack_voice: () => voice,
    learn_slack_voice: () => (voice = LEARNED_VOICE),
    set_slack_voice: (a: Record<string, unknown>) => (voice = replaceGuide(voice, a.guide as string)),
    slack_threads: () => threads,
    slack_thread_messages: (a: Record<string, unknown>) => (find(a) ? messages[a.id as number] : []),
    read_slack_thread: (a: Record<string, unknown>) => void (threads = threads.map((t) => (t.id === a.id ? readToEnd(t, messages[t.id] ?? []) : t))),
    end_slack_thread: (a: Record<string, unknown>) => void (threads = threads.filter((t) => t.id !== a.id)),
    bring_claude_into_slack_thread: (a: Record<string, unknown>) => seeAll(a.id as number, { agent_item: SLACK_CLAUDE }),
    update_slack_claude: (a: Record<string, unknown>) => seeAll(a.id as number, {}),
    slack_image: (a: Record<string, unknown>) => (a.file === CHART_FILE.id ? CHART : Promise.reject(`No image ${a.file}.`)),
    slack_post_reply: (a: Record<string, unknown>) => {
      if (status.needs_resign_in) throw "Sign in to Slack again to send.";
      const id = a.id as number;
      messages[id] = withReply(messages[id] ?? [], a.text as string);
    },
    refresh_slack_thread: () => undefined,
    send_to_slack: async () => {
      if (status.needs_resign_in) throw "Sign in to Slack again to send.";
      await new Promise((done) => setTimeout(done, 1000));
    },
    set_slack_projects: (a: Record<string, unknown>) => ((threads = threads.map((t) => (t.id === a.id ? { ...t, projects: a.projects as string[] } : t))), find(a)),
  };
}
