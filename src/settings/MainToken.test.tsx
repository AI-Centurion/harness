// The main login's token for GitHub: getting one on the setup page (Setup.tsx) and in Settings → Remote work.
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { useState } from "react";
import { beforeEach, expect, test, vi } from "vitest";
import { MainTokenRow } from "./remoteWork/MainTokenRow";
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

// The row as the GitHub runners card holds it.
function Row() {
  const [saved, setSaved] = useState<boolean | null>(false);
  return <MainTokenRow saved={saved} setSaved={setSaved} />;
}
const openForm = () => fireEvent.click(button("Create the main login's token"));

test("Settings creates the token and then offers to replace it", async () => {
  render(<Row />);
  expect(screen.getByText("None")).toBeTruthy();
  openForm();
  expect(screen.getByTestId("terminal").textContent).toBe("claude-token");
  paste("  sk-ant-oat01-abc def ");
  fireEvent.click(button("Save token"));
  expect(await screen.findByText("Saved")).toBeTruthy();
  expect(calls("save_main_claude_token")).toEqual([{ token: "sk-ant-oat01-abcdef" }]);
  expect(button("Replace the main login's token")).toBeTruthy();
  expect(screen.queryByTestId("terminal")).toBeNull();
});

test("a refused token keeps the form open and says why; Cancel closes it", async () => {
  answers.save_main_claude_token = refuse("Paste the token.");
  render(<Row />);
  openForm();
  fireEvent.click(button("Save token"));
  expect(await screen.findByText("Paste the token.")).toBeTruthy();
  fireEvent.click(button("Cancel"));
  expect(screen.queryByTestId("terminal")).toBeNull();
  expect(screen.getByText("None")).toBeTruthy();
});

test("claude setup-token can be started again once it has ended", async () => {
  render(<Row />);
  openForm();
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
