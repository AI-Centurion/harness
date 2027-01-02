// Settings → Slack on the phone: it shows the sign-in's state, and says Not connected only once the Mac has answered.
import { render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { expect, test, vi } from "vitest";
import { SlackSettings } from "./SlackSettings";
import { slackAnswers } from "../mock/slack";

vi.mock("../transport", async (original) => ({ ...(await original<typeof import("../transport")>()), isRemote: true }));

test("on the phone a signed-out Mac shows Not connected, after the answer, with no sign-in button", async () => {
  let answer: (s: unknown) => void = () => {};
  vi.mocked(invoke).mockImplementation((async () => new Promise<unknown>((resolve) => (answer = resolve))) as typeof invoke);
  render(<SlackSettings showSignedIn={() => {}} />);
  expect(screen.queryByText("Not connected")).toBeNull();
  answer(slackAnswers(false).slack_status());
  expect(await screen.findByText("Not connected")).toBeTruthy();
  expect(screen.getByText("Sign in to Slack in Harness on your Mac.")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Sign in with Slack" })).toBeNull();
});

test("on the phone a signed-in Mac shows the workspace with no Disconnect button", async () => {
  vi.mocked(invoke).mockImplementation((async (cmd: string) => (cmd === "slack_status" ? slackAnswers(true).slack_status() : null)) as typeof invoke);
  render(<SlackSettings showSignedIn={() => {}} />);
  expect(await screen.findByText("Acme")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Disconnect" })).toBeNull();
});
