// Settings → Slack on the phone: it shows the sign-in's state, and says Not signed in only once the Mac has answered.
import { render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { expect, test, vi } from "vitest";
import { SlackSettings } from "./SlackSettings";
import { slackAnswers } from "../mock/slack";

vi.mock("../transport", async (original) => ({ ...(await original<typeof import("../transport")>()), isRemote: true }));

test("on the phone a signed-out Mac shows Not signed in, after the answer, with no Authorize button", async () => {
  let answer: (s: unknown) => void = () => {};
  vi.mocked(invoke).mockImplementation((async () => new Promise<unknown>((resolve) => (answer = resolve))) as typeof invoke);
  render(<SlackSettings />);
  expect(screen.queryByText(/Not signed in/)).toBeNull();
  answer(slackAnswers(false).slack_status());
  expect(await screen.findByText("Not signed in. You can sign in to Slack in Harness on your Mac.")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Authorize with Slack" })).toBeNull();
});

test("on the phone a signed-in Mac shows the workspace with no Sign out button", async () => {
  vi.mocked(invoke).mockImplementation((async (cmd: string) => (cmd === "slack_status" ? slackAnswers(true).slack_status() : null)) as typeof invoke);
  render(<SlackSettings />);
  expect(await screen.findByText("Acme")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Sign out" })).toBeNull();
});
