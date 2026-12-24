// Settings → Slack's voice section: Learn my voice, editing the guide, and when it was learned.
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, expect, test, vi } from "vitest";
import { SlackSettings } from "./SlackSettings";
import { learnedFrom } from "./SlackVoice";
import { slackAnswers } from "../mock/slack";

const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);

function backEnd(signedIn: boolean, overrides: Record<string, () => unknown> = {}) {
  const answers: Record<string, (a: Record<string, unknown>) => unknown> = { ...slackAnswers(signedIn), ...overrides };
  vi.mocked(invoke).mockImplementation((async (cmd: string, args: Record<string, unknown>) => answers[cmd]?.(args)) as typeof invoke);
}

beforeEach(() => backEnd(true));

test("signed out, there is no voice section", async () => {
  backEnd(false);
  render(<SlackSettings showSignedIn={() => {}} />);
  await screen.findByRole("button", { name: "Sign in with Slack" });
  expect(screen.queryByRole("button", { name: "Learn my voice" })).toBeNull();
});

test("Learn my voice waits for the guide, then shows it and when it was learned", async () => {
  let finish: () => void = () => {};
  const answers = slackAnswers(true);
  backEnd(true, { learn_slack_voice: () => new Promise((done) => (finish = () => done(answers.learn_slack_voice()))) });
  render(<SlackSettings showSignedIn={() => {}} />);
  expect(await screen.findByText("No guide yet.")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Learn my voice" }));
  expect(screen.getByText("Reading your messages…")).toBeTruthy();
  finish();
  const guide = (await screen.findByRole("textbox", { name: "Your voice" })) as HTMLTextAreaElement;
  await waitFor(() => expect(guide.value).toMatch(/^You write short, lower-case replies/));
  expect(screen.getByText(/^Learned from 200 messages on /)).toBeTruthy();
  expect(screen.getByRole("button", { name: "Learn again" })).toBeTruthy();
});

test("Save guide appears once the guide is edited and keeps the edit", async () => {
  render(<SlackSettings showSignedIn={() => {}} />);
  const guide = await screen.findByRole("textbox", { name: "Your voice" });
  expect(screen.queryByRole("button", { name: "Save guide" })).toBeNull();
  fireEvent.change(guide, { target: { value: "Short and plain." } });
  fireEvent.click(screen.getByRole("button", { name: "Save guide" }));
  await waitFor(() => expect(screen.queryByRole("button", { name: "Save guide" })).toBeNull());
  expect(calls("set_slack_voice")).toEqual([{ guide: "Short and plain." }]);
  expect(screen.getByText("Written by you.")).toBeTruthy();
});

test("a failed learn shows why", async () => {
  backEnd(true, { learn_slack_voice: () => Promise.reject("Slack found none of your messages in public channels.") });
  render(<SlackSettings showSignedIn={() => {}} />);
  fireEvent.click(await screen.findByRole("button", { name: "Learn my voice" }));
  expect(await screen.findByText("Slack found none of your messages in public channels.")).toBeTruthy();
});

test("learnedFrom says where the guide came from", () => {
  expect(learnedFrom(null)).toBe("No guide yet.");
  expect(learnedFrom({ guide: "x", messages: 0, learned_at: 0 })).toBe("Written by you.");
  expect(learnedFrom({ guide: "x", messages: 150, learned_at: 1765900000 })).toMatch(/^Learned from 150 messages on /);
});
