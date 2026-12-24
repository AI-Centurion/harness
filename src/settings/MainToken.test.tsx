// The main login's token for GitHub: getting one on the setup page (Setup.tsx) and in Settings → Accounts.
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, expect, test, vi } from "vitest";
import { MainTokenSetting } from "./MainTokenSetting";
import { Setup } from "./Setup";

const terminal = vi.hoisted(() => ({ runs: 0, exit: () => {} }));
vi.mock("../terminal", async () => {
  const { useEffect } = await import("react");
  return {
    SessionTerminal: ({ setup, onExit }: { setup: string; onExit: () => void }) => {
      useEffect(() => void (terminal.runs++, (terminal.exit = onExit)), []);
      return <div data-testid="terminal">{setup}</div>;
    },
  };
});

const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);
let answers: Record<string, () => unknown>;
beforeEach(() => {
  terminal.runs = 0;
  answers = { main_claude_token_saved: () => false };
  vi.mocked(invoke).mockImplementation((async (cmd: string) => answers[cmd]?.() ?? null) as typeof invoke);
});
const refuse = (reason: string) => () => {
  throw reason;
};

const ALL_FOUND = { items: [{ name: "claude", found: true }], restart: false, backup: true };
const button = (name: string) => screen.getByRole("button", { name });
const paste = (value: string) => fireEvent.change(screen.getByLabelText("Main login's token"), { target: { value } });

test("Settings creates the token and then offers to replace it", async () => {
  render(<MainTokenSetting />);
  expect(await screen.findByText(": none")).toBeTruthy();
  fireEvent.click(button("Create token"));
  expect(screen.getByTestId("terminal").textContent).toBe("claude-token");
  paste("  sk-ant-oat01-abc def ");
  fireEvent.click(button("Save token"));
  expect(await screen.findByText(": saved")).toBeTruthy();
  expect(calls("save_main_claude_token")).toEqual([{ token: "sk-ant-oat01-abcdef" }]);
  expect(button("Replace token")).toBeTruthy();
  expect(screen.queryByTestId("terminal")).toBeNull();
});

test("a refused token keeps the form open and says why; Cancel closes it", async () => {
  answers.save_main_claude_token = refuse("Paste the token.");
  render(<MainTokenSetting />);
  await screen.findByText(": none");
  fireEvent.click(button("Create token"));
  fireEvent.click(button("Save token"));
  expect(await screen.findByText("Paste the token.")).toBeTruthy();
  fireEvent.click(button("Cancel"));
  expect(screen.queryByTestId("terminal")).toBeNull();
  expect(screen.getByText(": none")).toBeTruthy();
});

test("Settings says when the Keychain does not answer", async () => {
  answers.main_claude_token_saved = refuse("The Keychain did not answer.");
  render(<MainTokenSetting />);
  expect(await screen.findByText("The Keychain did not answer.")).toBeTruthy();
  expect(screen.queryByText(/: (saved|none)/)).toBeNull();
});

test("claude setup-token can be started again once it has ended", async () => {
  render(<MainTokenSetting />);
  fireEvent.click(button("Create token"));
  act(() => terminal.exit());
  fireEvent.click(button("Start it again"));
  expect(terminal.runs).toBe(2);
  expect(screen.queryByRole("button", { name: "Start it again" })).toBeNull();
});

test("setup's last step gets the token, or is skipped", async () => {
  const onDone = vi.fn();
  render(<Setup check={ALL_FOUND} onDone={onDone} />);
  expect(await screen.findByRole("heading", { name: "Create a token for GitHub" })).toBeTruthy();
  paste("tok");
  fireEvent.click(button("Save token"));
  await waitFor(() => expect(onDone).toHaveBeenCalledTimes(1));
  fireEvent.click(button("Skip"));
  expect(onDone).toHaveBeenCalledTimes(2);
});

test("setup passes over the token step when one is saved, and shows it when the Keychain does not answer", async () => {
  const onDone = vi.fn();
  answers.main_claude_token_saved = () => true;
  const page = render(<Setup check={ALL_FOUND} onDone={onDone} />);
  await waitFor(() => expect(onDone).toHaveBeenCalledTimes(1));
  expect(screen.queryByRole("heading")).toBeNull();
  page.unmount();
  answers.main_claude_token_saved = refuse("locked");
  render(<Setup check={ALL_FOUND} onDone={onDone} />);
  expect(await screen.findByRole("button", { name: "Skip" })).toBeTruthy();
});
