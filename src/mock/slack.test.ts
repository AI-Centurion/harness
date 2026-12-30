// The mock back end's Slack commands, as the browser mock (npm run mock) answers them.
import { afterEach, expect, test, vi } from "vitest";
import { senderOfTab, slackAnswers, SLACK_THREADS } from "./slack";

afterEach(() => void vi.useRealTimers());

test("Send to Slack fails until the busy queue signs in again, then answers after a second", async () => {
  vi.useFakeTimers();
  const slack = slackAnswers(true);
  await expect(slack.send_to_slack()).rejects.toBe("Sign in to Slack again to send.");
  expect(slack.slack_sign_in().needs_resign_in).toBe(false);
  let answered = false;
  const sending = slack.send_to_slack().then(() => (answered = true));
  await vi.advanceTimersByTimeAsync(999);
  expect(answered).toBe(false);
  await vi.advanceTimersByTimeAsync(1);
  await sending;
  expect(answered).toBe(true);
  expect(slack.slack_sign_out()).toEqual({ workspace: null, mentions: false, needs_resign_in: false, reaction: "reindeer-harness", muted_senders: [] });
});

test("signed out, the mock has no conversations and needs no new sign-in", () => {
  const slack = slackAnswers(false);
  expect(slack.slack_status()).toEqual({ workspace: null, mentions: false, needs_resign_in: false, reaction: "reindeer-harness", muted_senders: [] });
  expect(slack.slack_threads()).toEqual([]);
});

test("a conversation's projects are set on it alone, and bringing in Claude marks only it seen", () => {
  const slack = slackAnswers(true);
  expect(slack.set_slack_projects({ id: 2, projects: ["web"] })?.projects).toEqual(["web"]);
  const claude = slack.bring_claude_into_slack_thread({ id: 1 });
  expect([claude?.agent_item, claude?.seen_ts]).toEqual([117, expect.any(String)]);
  expect(slack.slack_threads().map((t) => [t.id, t.projects, t.agent_item])).toEqual([
    [1, SLACK_THREADS[0].projects, 117],
    [2, ["web"], null],
    [3, SLACK_THREADS[2].projects, 300],
    [4, [], 114],
  ]);
});

test("a voice guide of only spaces forgets the voice", () => {
  const slack = slackAnswers(true);
  expect(slack.learn_slack_voice().guide).toBeTruthy();
  expect(slack.set_slack_voice({ guide: "  short and lower case  " })?.guide).toBe("short and lower case");
  expect(slack.set_slack_voice({ guide: "   " })).toBeNull();
  expect(slack.set_slack_voice({ guide: "brief" })).toEqual({ messages: 0, learned_at: 0, guide: "brief" });
});

test("reading, ending and updating a conversation, and switching mentions, change only what they name", () => {
  const slack = slackAnswers(true);
  expect(slack.slack_cancel_sign_in()).toBeNull();
  expect(slack.slack_voice()).toBeNull();
  slack.set_slack_mentions({ on: false });
  expect(slack.slack_status().mentions).toBe(false);
  expect(slack.slack_thread_messages({ id: 1 }).length).toBeGreaterThan(0);
  slack.read_slack_thread({ id: 1 });
  expect(slack.slack_threads().map((t) => t.unread)).toEqual([0, SLACK_THREADS[1].unread, SLACK_THREADS[2].unread, 1]);
  const updated = slack.update_slack_claude({ id: 2 });
  expect([updated?.agent_item, updated?.seen_ts]).toEqual([null, expect.any(String)]);
  slack.end_slack_thread({ id: 1 });
  expect(slack.slack_threads().map((t) => t.id)).toEqual([2, 3, 4]);
  expect(slack.slack_thread_messages({ id: 1 })).toEqual([]);
});

test("reading a conversation moves its read position to its newest message, never back, and only while Slack gives one", () => {
  const slack = slackAnswers(true);
  [1, 2, 3, 4].forEach((id) => slack.read_slack_thread({ id }));
  expect(slack.slack_threads().map((t) => [t.unread, t.read_ts])).toEqual([
    [0, "1765900180.000400"],
    [0, "1765903720.000000"],
    [0, null],
    [0, null],
  ]);
});

test("reading a conversation from Slack again answers nothing and leaves its messages as they were", () => {
  const slack = slackAnswers(true);
  const before = slack.slack_thread_messages({ id: 1 });
  expect(slack.refresh_slack_thread()).toBeUndefined();
  expect(slack.slack_thread_messages({ id: 1 })).toEqual(before);
});

test("Mute adds the tab's sender after Google Calendar and ends the tab; Unmute takes it off", () => {
  const slack = slackAnswers(true);
  slack.mute_slack_sender({ id: 2 });
  expect(slack.slack_threads().map((t) => t.id)).toEqual([1, 3, 4]);
  expect(slack.slack_status().muted_senders.map((s) => s.name)).toEqual(["Google Calendar", "ann"]);
  expect(slack.unmute_slack_sender({ userId: "U0CALENDAR" }).map((s) => s.name)).toEqual(["ann"]);
});

test("a tab with no one to mute, or no tab, says so", () => {
  const quiet = { 1: [{ ts: "1.0", user: "U1", name: "ann", text: "hi", mention: false, files: [], forwarded: [] }] };
  expect(() => senderOfTab(SLACK_THREADS, quiet, 1)).toThrow("No message here calls on you");
  expect(() => senderOfTab(SLACK_THREADS, {}, 9)).toThrow("No message here calls on you");
  expect(senderOfTab(SLACK_THREADS, {}, 2)).toEqual({ user_id: "U-ann", name: "ann" });
  const called = { 1: [{ ts: "1.0", user: "U2", name: "bob", text: "@me", mention: true, files: [], forwarded: [] }] };
  expect(senderOfTab(SLACK_THREADS, called, 1)).toEqual({ user_id: "U-bob", name: "bob" });
});
