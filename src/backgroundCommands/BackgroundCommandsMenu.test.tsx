import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { backend, calls, fail, settle } from "../log/log.helpers";
import { LogView } from "../log";
import { type BackgroundCommand, BackgroundCommandsMenu } from "./BackgroundCommandsMenu";

const NOW = Date.parse("2026-12-22T05:02:35Z");
const command = (over: Partial<BackgroundCommand> = {}): BackgroundCommand => ({
  task_id: "b1",
  description: "Wait for the pull request's checks to finish",
  command: "harness-command pr --wait",
  started_at: "2026-12-22T05:00:00Z",
  ...over,
});
const AGENT = { sessionId: "s1", transcript: "s1" };

beforeEach(() => void vi.useFakeTimers({ now: NOW }));
afterEach(() => void vi.useRealTimers());

const pass = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));

async function openMenu() {
  render(<BackgroundCommandsMenu {...AGENT} />);
  await settle();
  fireEvent.click(screen.getByRole("button", { name: /in the background/ }));
  return within(screen.getByRole("dialog", { name: "Running in the background" }));
}

test("the button shows only while the agent has commands in the background, and says how many", async () => {
  let commands: BackgroundCommand[] = [];
  backend({ background_commands: () => commands });
  render(<BackgroundCommandsMenu {...AGENT} />);
  await settle();
  expect(screen.queryByRole("button")).toBeNull();
  commands = [command(), command({ task_id: "b2" })];
  await pass(3000);
  expect(screen.getByRole("button", { name: "2 running in the background" }).textContent).toBe("2 running in the background ▾");
  commands = [];
  await pass(3000);
  expect(screen.queryByRole("button")).toBeNull();
  expect(calls("background_commands")[0]).toEqual(AGENT);
});

test("each command shows its description, command line and a time that counts up", async () => {
  backend({ background_commands: () => [command(), command({ task_id: "b2", description: "A command in the background", command: null })] });
  const menu = await openMenu();
  const [first, second] = menu.getAllByRole("button");
  expect(first.textContent).toBe("Wait for the pull request's checks to finishharness-command pr --wait2m 35s");
  await pass(1000);
  expect(first.textContent).toContain("2m 36s");
  expect(second.querySelector("code")).toBeNull();
  expect(second.textContent).toContain("A command in the background");
});

test("a click opens a command's latest output, read again while open, and a second click shuts it", async () => {
  let output = "";
  backend({ background_commands: () => [command()], background_command_output: () => output });
  const menu = await openMenu();
  const row = menu.getByRole("button", { name: /checks to finish/ });
  fireEvent.click(row);
  await settle();
  expect(menu.getByLabelText("Command output").textContent).toBe("No output yet.");
  output = "rust: in progress";
  await pass(2000);
  expect(menu.getByLabelText("Command output").textContent).toBe(output);
  expect(calls("background_command_output")[0]).toEqual({ ...AGENT, taskId: "b1" });
  fireEvent.click(row);
  expect(menu.queryByLabelText("Command output")).toBeNull();
  const reads = calls("background_command_output").length;
  await pass(10000);
  expect(calls("background_command_output")).toHaveLength(reads);
});

test("output that cannot be read says why", async () => {
  backend({ background_commands: () => [command()], background_command_output: fail("This command no longer runs.") });
  const menu = await openMenu();
  fireEvent.click(menu.getByRole("button", { name: /checks to finish/ }));
  await settle();
  expect(menu.getByText("This command no longer runs.")).toBeTruthy();
});

test("a conversation's transcript shows the menu beside no GitHub one, and Escape closes it without stopping the agent", async () => {
  backend({ background_commands: () => [command()] });
  render(<LogView sessionId="c1" transcript="c1" conversation agent={{ name: "Talk", working: true, pane: "%7" }} />);
  await settle();
  expect(screen.queryByRole("button", { name: /on GitHub/ })).toBeNull();
  const button = screen.getByRole("button", { name: /in the background/ });
  fireEvent.click(button);
  fireEvent.keyDown(document.activeElement!, { key: "Escape" });
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(document.activeElement).toBe(button);
  expect(calls("interrupt_pane")).toEqual([]);
  expect(calls("background_commands")[0]).toEqual({ sessionId: "c1", transcript: "c1" });
});
