// Send to Slack under the blocks of a Slack thread Claude's log, and the notice that the sign-in needs renewing.
import { act, cleanup, fireEvent, render, renderHook, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { expect, test, vi } from "vitest";
import { CopyBox, Markdown } from "../markdown";
import { SLACK_THREADS } from "../mock/slack";
import { SlackSettings } from "../settings/SlackSettings";
import { SlackReplyContext } from "./SendToSlack";
import { SignInAgainNotice } from "./SignInAgain";
import { useSlackReply } from "./useSlackReply";

// The real mermaid takes seconds to load, which slowed the tests after the diagram one; this one never draws.
vi.mock("mermaid", () => ({ default: { initialize: vi.fn(), render: () => new Promise(() => {}) } }));

const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);
const backEnd = (answers: Record<string, (a: Record<string, unknown>) => unknown>) =>
  vi.mocked(invoke).mockImplementation((async (cmd: string, args: Record<string, unknown>) => answers[cmd]?.(args)) as typeof invoke);
const REPLY = { conversationId: 117, where: "the thread in #billing" };
const inSlackLog = (text: string) => (
  <SlackReplyContext.Provider value={REPLY}>
    <CopyBox text={text} sendable>
      {text}
    </CopyBox>
  </SlackReplyContext.Provider>
);
const sendButton = () => screen.queryByRole("button", { name: /Send to Slack|Sending…|Sent|Retry/ });

test("a block outside a Slack thread Claude's log, or one that is not sendable, has no Send to Slack button", () => {
  render(<CopyBox text="hi" sendable>hi</CopyBox>);
  expect(sendButton()).toBeNull();
  render(
    <SlackReplyContext.Provider value={REPLY}>
      <CopyBox text="a tool line">a tool line</CopyBox>
    </SlackReplyContext.Provider>,
  );
  expect(sendButton()).toBeNull();
});

test("Send to Slack posts the text as it is, says Sending… then Sent, and a block sent once stays sent", async () => {
  let done: () => void = () => {};
  backEnd({ send_to_slack: () => new Promise<void>((r) => (done = r)) });
  const page = render(inSlackLog("yep, *merged* it"));
  fireEvent.click(screen.getByRole("button", { name: "Send to Slack" }));
  expect(screen.getByRole("button", { name: "Sending…" }).hasAttribute("disabled")).toBe(true);
  expect(calls("send_to_slack")).toEqual([{ conversationId: 117, text: "yep, *merged* it" }]);
  await act(async () => done());
  expect(screen.getByRole("button", { name: "Sent" }).hasAttribute("disabled")).toBe(true);
  page.unmount();
  render(inSlackLog("yep, *merged* it"));
  expect(screen.getByRole("button", { name: "Sent" }).hasAttribute("disabled")).toBe(true);
});

test("a failed send shows Slack's error and Retry sends again", async () => {
  let fail = true;
  backEnd({ send_to_slack: async () => { if (fail) throw "Slack refused chat.postMessage: not_in_channel"; } });
  render(inSlackLog("try this one"));
  fireEvent.click(screen.getByRole("button", { name: "Send to Slack" }));
  expect(await screen.findByText("Slack refused chat.postMessage: not_in_channel")).toBeTruthy();
  fail = false;
  fireEvent.click(screen.getByRole("button", { name: "Retry" }));
  expect(await screen.findByRole("button", { name: "Sent" })).toBeTruthy();
  expect(screen.queryByText(/not_in_channel/)).toBeNull();
});

test("a code block of Claude's in a Slack thread Claude's log gets its own Send to Slack button, a diagram none", () => {
  render(
    <SlackReplyContext.Provider value={REPLY}>
      <Markdown text={"```\nthe reply\n```\n\n```mermaid\ngraph TD; a-->b\n```"} />
    </SlackReplyContext.Provider>,
  );
  expect(screen.getAllByRole("button", { name: "Send to Slack" })).toHaveLength(1);
});

test("only the conversation a Slack thread brought Claude in as gets a reply target, and only for the owner", async () => {
  backEnd({ slack_threads: () => [{ ...SLACK_THREADS[0], agent_item: 117 }, { ...SLACK_THREADS[1], agent_item: 118 }] });
  const thread = renderHook(() => useSlackReply(117, true));
  const channel = renderHook(() => useSlackReply(118, true));
  const other = renderHook(() => useSlackReply(5, true));
  const guest = renderHook(() => useSlackReply(117, false));
  // Inside act, so React renders the answer at once rather than on a timer a busy test run can starve.
  await act(async () => {});
  expect(thread.result.current).toEqual({ conversationId: 117, where: "the thread in #billing" });
  expect(channel.result.current).toEqual({ conversationId: 118, where: "the DM with ann" });
  expect([other.result.current, guest.result.current]).toEqual([null, null]);
});

test("a sign-in without chat:write shows the notice, and signing in again clears it", async () => {
  const signedIn = (needs_resign_in: boolean) => ({ workspace: { team_id: "T", team: "Acme", url: "", user_id: "U", user: "me", expires_at: 0 }, mentions: true, needs_resign_in, reaction: "reindeer-harness", ignored_senders: [] });
  backEnd({ slack_status: () => signedIn(true), slack_sign_in: () => signedIn(false), slack_voice: () => null });
  render(<SignInAgainNotice />);
  render(<SlackSettings showSignedIn={() => {}} />);
  const notice = () => screen.queryByText("Sign in to Slack again so Harness can show images and your workspace's emoji, and post as you.");
  await waitFor(() => expect(notice()).toBeTruthy());
  fireEvent.click(screen.getByRole("button", { name: "Sign in again" }));
  await waitFor(() => expect(notice()).toBeNull());
  // Settings reads the state on its own.
  fireEvent.click(screen.getByRole("button", { name: "Sign in with Slack" }));
  await waitFor(() => expect(screen.queryByRole("button", { name: "Sign in with Slack" })).toBeNull());
});

test("a block that mounts again while its send is on its way says Sending…, then how the send ended", async () => {
  const answers: { ok: () => void; fail: (e: string) => void }[] = [];
  backEnd({ send_to_slack: () => new Promise<void>((ok, fail) => answers.push({ ok, fail })) });
  render(inSlackLog("first")).unmount();
  render(inSlackLog("second")).unmount();
  for (const text of ["first", "second"]) fireEvent.click((render(inSlackLog(text)), screen.getByRole("button", { name: "Send to Slack" })));
  expect(calls("send_to_slack")).toHaveLength(2);
  cleanup();
  render(inSlackLog("first"));
  render(inSlackLog("second"));
  expect(screen.getAllByRole("button", { name: "Sending…" })).toHaveLength(2);
  await act(async () => {
    answers[0].ok();
    answers[1].fail("Slack refused chat.postMessage: channel_not_found");
  });
  expect(screen.getByRole("button", { name: "Sent" }).hasAttribute("disabled")).toBe(true);
  expect(screen.getByText("Slack refused chat.postMessage: channel_not_found")).toBeTruthy();
  expect(screen.getByRole("button", { name: "Retry" }).hasAttribute("disabled")).toBe(false);
});

test("the notice stays hidden when the sign-in's state can't be read, and shows why a new sign-in failed", async () => {
  backEnd({ slack_status: async () => { throw "no database"; } });
  const hidden = render(<SignInAgainNotice />);
  await act(async () => {});
  expect(hidden.container.innerHTML).toBe("");
  hidden.unmount();
  const signedIn = { workspace: { team_id: "T", team: "Acme", url: "", user_id: "U", user: "me", expires_at: 0 }, mentions: true, needs_resign_in: true };
  backEnd({ slack_status: () => signedIn, slack_sign_in: async () => { throw "The sign-in was cancelled."; } });
  render(<SignInAgainNotice />);
  fireEvent.click(await screen.findByRole("button", { name: "Sign in again" }));
  expect(await screen.findByText("The sign-in was cancelled.")).toBeTruthy();
  expect(screen.getByRole("button", { name: "Sign in again" }).hasAttribute("disabled")).toBe(false);
  expect(screen.getByText("Sign in to Slack again so Harness can show images and your workspace's emoji, and post as you.")).toBeTruthy();
});

test("a block whose text changes while its send is on its way offers to send the new text, with no error shown", async () => {
  let done: () => void = () => {};
  backEnd({ send_to_slack: () => new Promise<void>((r) => (done = r)) });
  const page = render(inSlackLog("draft one"));
  expect(page.container.querySelector(".error")).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Send to Slack" }));
  page.rerender(inSlackLog("draft two"));
  await act(async () => done());
  expect(screen.getByRole("button", { name: "Send to Slack" }).hasAttribute("disabled")).toBe(false);
  expect(page.container.querySelector(".error")).toBeNull();
});

test("a conversation that changes before Slack's threads arrive gets no reply target from the old one", async () => {
  const answers: ((t: unknown) => void)[] = [];
  backEnd({ slack_threads: () => new Promise((r) => answers.push(r)) });
  const hook = renderHook(({ id }) => useSlackReply(id, true), { initialProps: { id: 117 } });
  hook.rerender({ id: 5 });
  await act(async () => answers.forEach((answer) => answer([{ ...SLACK_THREADS[0], agent_item: 117 }])));
  expect(hook.result.current).toBeNull();
});

test("the notice shows no error until a sign-in fails, and waits for Slack while signing in", async () => {
  let finish: () => void = () => {};
  const signedIn = { workspace: { team_id: "T", team: "Acme", url: "", user_id: "U", user: "me", expires_at: 0 }, mentions: true, needs_resign_in: true };
  backEnd({ slack_status: () => signedIn, slack_sign_in: () => new Promise((_, fail) => (finish = () => fail("The sign-in was cancelled."))) });
  const page = render(<SignInAgainNotice />);
  fireEvent.click(await screen.findByRole("button", { name: "Sign in again" }));
  expect(page.container.querySelector(".error")).toBeNull();
  expect(screen.getByRole("button", { name: "Waiting for Slack…" }).hasAttribute("disabled")).toBe(true);
  await act(async () => finish());
  expect(screen.getByRole("button", { name: "Sign in again" }).hasAttribute("disabled")).toBe(false);
});
