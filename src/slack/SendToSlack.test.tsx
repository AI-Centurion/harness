// Send to Slack under the blocks of a Slack thread Claude's log, and the notice that the sign-in needs renewing.
import { act, fireEvent, render, renderHook, screen, waitFor } from "@testing-library/react";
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
  expect(channel.result.current).toEqual({ conversationId: 118, where: "DM with ann" });
  expect([other.result.current, guest.result.current]).toEqual([null, null]);
});

test("a sign-in without chat:write shows the notice, and signing in again clears it", async () => {
  const signedIn = (needs_resign_in: boolean) => ({ workspace: { team_id: "T", team: "Acme", url: "", user_id: "U", user: "me", expires_at: 0 }, mentions: true, needs_resign_in });
  backEnd({ slack_status: () => signedIn(true), slack_sign_in: () => signedIn(false), slack_voice: () => null });
  render(<SignInAgainNotice />);
  render(<SlackSettings />);
  await waitFor(() => expect(screen.getAllByText("Sign in to Slack again so Send to Slack can post as you.")).toHaveLength(2));
  fireEvent.click(screen.getAllByRole("button", { name: "Sign in again" })[0]);
  await waitFor(() => expect(screen.getAllByText("Sign in to Slack again so Send to Slack can post as you.")).toHaveLength(1));
});
