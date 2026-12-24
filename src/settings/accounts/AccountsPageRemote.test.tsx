// Settings → Accounts on the phone (isRemote): the accounts are listed, and none can be added or removed.
import { render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { expect, test, vi } from "vitest";
import { AccountsPage } from "./AccountsPage";
import { ACCOUNTS } from "../../mock/fixtures";

vi.mock("../../transport", async (original) => ({ ...(await original<typeof import("../../transport")>()), isRemote: true }));

test("the phone lists each account with its kind and pause, and offers no form", async () => {
  vi.mocked(invoke).mockImplementation((async (cmd: string) => {
    if (cmd === "list_claude_accounts") return ACCOUNTS;
    if (cmd === "list_paused_claude_accounts") return ["work"];
    if (cmd === "get_settings") return { automatic: true };
  }) as typeof invoke);
  render(<AccountsPage showCount={() => {}} />);
  expect(await screen.findByText("DeepSeek")).toBeTruthy();
  expect(screen.getByText("Claude, paused: skipped when switching")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Add account" })).toBeNull();
  expect(screen.getByRole("switch", { name: "Trim prompts" })).toBeTruthy();
});

test("the phone shows why the list is missing", async () => {
  vi.mocked(invoke).mockImplementation((async (cmd: string) => {
    if (cmd === "list_claude_accounts") throw "The list could not be read.";
    if (cmd === "get_settings") return { automatic: false };
  }) as typeof invoke);
  render(<AccountsPage showCount={() => {}} />);
  expect(await screen.findByText("The list could not be read.")).toBeTruthy();
});
