// Settings → Slack: signing in through the browser, signing out, the mentions box and the reaction emoji.
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, expect, test, vi } from "vitest";
import { SlackSettings } from "./SlackSettings";
import { slackAnswers } from "../mock/slack";

const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);

function backEnd(signedIn: boolean, overrides: Record<string, () => unknown> = {}) {
  const answers: Record<string, (a: Record<string, unknown>) => unknown> = { ...slackAnswers(signedIn), ...overrides };
  vi.mocked(invoke).mockImplementation((async (cmd: string, args: Record<string, unknown>) => answers[cmd]?.(args)) as typeof invoke);
}

beforeEach(() => backEnd(false));

test("signed out, Authorize with Slack signs in and shows the workspace with mentions checked", async () => {
  render(<SlackSettings />);
  fireEvent.click(await screen.findByRole("button", { name: "Authorize with Slack" }));
  expect(await screen.findByText("Acme")).toBeTruthy();
  expect(screen.getByText(/as me/)).toBeTruthy();
  const box = screen.getByRole("checkbox", { name: "Process new mentions and integrate with Collaborate" }) as HTMLInputElement;
  expect(box.checked).toBe(true);
  expect(screen.queryByRole("button", { name: "Authorize with Slack" })).toBeNull();
  expect(screen.queryByText(/Sign in to Slack again/)).toBeNull();
  expect(document.querySelector(".slack-settings .error")).toBeNull();
});

test("nothing says signed out before the back end answers", async () => {
  let answer: (s: unknown) => void = () => {};
  backEnd(true, { slack_status: () => new Promise((resolve) => (answer = resolve)) });
  render(<SlackSettings />);
  expect(screen.queryByRole("button", { name: "Authorize with Slack" })).toBeNull();
  answer(slackAnswers(true).slack_status());
  expect(await screen.findByRole("button", { name: "Sign out" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Authorize with Slack" })).toBeNull();
});

test("a status that fails to load shows the error and not the signed-out view", async () => {
  backEnd(true, { slack_status: () => Promise.reject("database is locked") });
  render(<SlackSettings />);
  expect(await screen.findByText("database is locked")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Authorize with Slack" })).toBeNull();
});

test("while the browser is open the tab waits, and Cancel stops the sign-in", async () => {
  let fail: (e: string) => void = () => {};
  backEnd(false, { slack_sign_in: () => new Promise((_, reject) => (fail = reject)) });
  render(<SlackSettings />);
  fireEvent.click(await screen.findByRole("button", { name: "Authorize with Slack" }));
  expect(screen.getByText(/Waiting for you to answer on Slack's page/)).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
  expect(calls("slack_cancel_sign_in")).toHaveLength(1);
  fail("Slack sign-in was cancelled.");
  expect(await screen.findByText("Slack sign-in was cancelled.")).toBeTruthy();
  expect(screen.getByRole("button", { name: "Authorize with Slack" })).toBeTruthy();
});

test("the mentions box is saved as it changes, and Sign out forgets the workspace", async () => {
  backEnd(true);
  render(<SlackSettings />);
  const box = (await screen.findByRole("checkbox", { name: "Process new mentions and integrate with Collaborate" })) as HTMLInputElement;
  fireEvent.click(box);
  await waitFor(() => expect(box.checked).toBe(false));
  expect(calls("set_slack_mentions")).toEqual([{ on: false }]);
  fireEvent.click(screen.getByRole("button", { name: "Sign out" }));
  expect(await screen.findByRole("button", { name: "Authorize with Slack" })).toBeTruthy();
  expect(screen.queryByRole("checkbox")).toBeNull();
});

test("the reaction emoji starts as reindeer-harness and is saved without colons when the field is left", async () => {
  backEnd(true);
  render(<SlackSettings />);
  const field = (await screen.findByRole("textbox", { name: "Reaction emoji" })) as HTMLInputElement;
  expect(field.value).toBe("reindeer-harness");
  const uses = await screen.findByText(/No message you can see in Slack has a/);
  expect(uses.textContent).toBe("No message you can see in Slack has a  reaction yet.");
  expect(uses.querySelector("img.slack-emoji")?.getAttribute("alt")).toBe(":reindeer-harness:");
  fireEvent.change(field, { target: { value: ":eyes:" } });
  fireEvent.blur(field);
  await waitFor(() => expect(field.value).toBe("eyes"));
  expect(calls("set_slack_reaction")).toEqual([{ emoji: ":eyes:" }]);
  expect(document.getElementById("slack-reaction-help")?.textContent).toMatch(/^React to a message with 👀/);
  expect((await screen.findByText(/16,089 messages you can see in Slack already have a/)).textContent).toMatch(/already have a 👀\uFE0F reaction/);
  fireEvent.blur(field);
  expect(calls("set_slack_reaction")).toHaveLength(1);
});
