// Settings → Accounts (accounts.tsx): the saved Claude and DeepSeek accounts, and the form that adds one.
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, expect, test, vi } from "vitest";
import { ClaudeAccounts } from "./accounts";
import { ACCOUNTS } from "./mock/fixtures";

const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);

beforeEach(() => {
  vi.mocked(invoke).mockImplementation((async (cmd: string) => {
    if (cmd === "list_claude_accounts") return ACCOUNTS;
    if (cmd === "list_paused_claude_accounts") return ["work"];
    if (cmd === "get_settings") return { automatic: true };
    return null;
  }) as typeof invoke);
});

test("a DeepSeek account is marked for queue workers only and has no pause button", async () => {
  render(<ClaudeAccounts />);
  await screen.findByText("deepseek");
  expect(screen.getByText("(DeepSeek: queue workers only)")).toBeTruthy();
  expect(screen.getByRole("button", { name: "Resume work" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: /Pause deepseek|Resume deepseek/ })).toBeNull();
});

test("removing a DeepSeek account asks about its API key, a Claude account about its token", async () => {
  render(<ClaudeAccounts />);
  fireEvent.click(await screen.findByRole("button", { name: "Remove deepseek" }));
  expect(screen.getByText("Remove deepseek and delete its API key from the Keychain?")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
  fireEvent.click(screen.getByRole("button", { name: "Remove work" }));
  expect(screen.getByText("Remove work and delete its token from the Keychain?")).toBeTruthy();
});

test("the form adds a Claude account with a token by default", async () => {
  render(<ClaudeAccounts />);
  await screen.findByText("deepseek");
  expect(screen.queryByText(/Runs queue workers only/)).toBeNull();
  fireEvent.change(screen.getByRole("textbox", { name: "Account name" }), { target: { value: "home" } });
  (screen.getByLabelText("Token") as HTMLInputElement).value = "tok";
  fireEvent.click(screen.getByRole("button", { name: "Add account" }));
  await waitFor(() => expect(calls("add_claude_account")).toEqual([{ name: "home", kind: "claude", token: "tok" }]));
});

test("choosing DeepSeek asks for an API key, says what the account is for, and sends the kind", async () => {
  render(<ClaudeAccounts />);
  await screen.findByText("deepseek");
  fireEvent.change(screen.getByRole("combobox", { name: "Account kind" }), { target: { value: "deepseek" } });
  expect(screen.getByText(/Runs queue workers only, on DeepSeek's models\. Automatic never picks it, and its model cannot read images\./)).toBeTruthy();
  expect(screen.queryByLabelText("Token")).toBeNull();
  fireEvent.change(screen.getByRole("textbox", { name: "Account name" }), { target: { value: "ds2" } });
  const key = screen.getByLabelText("API key") as HTMLInputElement;
  key.value = "sk-key";
  fireEvent.click(screen.getByRole("button", { name: "Add account" }));
  await waitFor(() => expect(calls("add_claude_account")).toEqual([{ name: "ds2", kind: "deepseek", token: "sk-key" }]));
  await waitFor(() => expect(key.value).toBe(""));
});
