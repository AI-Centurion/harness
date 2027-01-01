// Settings has a Messaging page only for the users messaging is on for.
import { act, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { expect, test, vi } from "vitest";
import { stubDialogElement } from "../test/dialogElement";
import { SettingsDialog } from "./SettingsDialog";

test.each([
  ["on", () => Promise.resolve(true), 1],
  ["off", () => Promise.resolve(false), 0],
  ["not known", () => Promise.reject("no answer"), 0],
])("with messaging %s", async (_, enabled, pages) => {
  stubDialogElement();
  const answers: Record<string, () => unknown> = {
    messaging_enabled: enabled,
    whatsapp_status: () => ({ state: "unlinked", code: null, account: null, error: null }),
    google_messages_status: () => ({ state: "unlinked", code: null, emoji: null, account: null, error: null }),
    list_claude_accounts: () => [],
    list_paused_claude_accounts: () => [],
    list_claude_account_thresholds: () => ({}),
    get_settings: () => new Promise(() => {}),
  };
  vi.mocked(invoke).mockImplementation((async (cmd: string) => answers[cmd]?.()) as typeof invoke);
  render(<SettingsDialog onClose={() => {}} onSaved={() => {}} />);
  await act(async () => {});
  expect(screen.queryAllByRole("tab", { hidden: true, name: "Messaging" })).toHaveLength(pages);
});
