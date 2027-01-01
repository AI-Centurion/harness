// Settings opened from the rules update notice: at Rules for agents, with the update unfolded, and a restore shows the
// old rules as stored, so a later save does not write the merged ones back.
import { act, fireEvent, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, expect, test, vi } from "vitest";
import { SettingsDialog } from "./SettingsDialog";

const LOADED = {
  rules: "- Merged.",
  default_rules: "- Default.",
  folders_location: "/code",
  notify_mac: true,
  auto_update: false,
  keep_awake: true,
  chimes: true,
  show_shortcuts: true,
  show_system_project: false,
  overnight_enabled: false,
  overnight_threshold: 70,
  sharing: true,
  agents_at_once: 1,
  working_trees_total: 8,
  theme: "dark",
  personas: { personas: [], newer: {} },
  default_personas: [],
};
const UPDATE = { incoming_rules: ["- Merged."], kept_rules: [], replaced_rules: "- Mine.", seen: true };

const answers: Record<string, () => unknown> = {
  get_settings: () => LOADED,
  get_plugins: () => ({ org: [], yours: [], allowed: {} }),
  list_claude_accounts: () => [],
  list_paused_claude_accounts: () => [],
  list_claude_account_thresholds: () => ({}),
  whatsapp_status: () => ({ state: "unlinked", code: null, account: null, error: null }),
  inbox_conversations: () => [],
  rules_last_update: () => UPDATE,
  restore_rules_before_update: () => "- Mine.",
};
const scrolled = vi.fn();

beforeEach(() => {
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  Element.prototype.scrollIntoView = function (this: Element, options) {
    scrolled(this.id, options);
  };
  scrolled.mockReset();
  vi.mocked(invoke).mockImplementation((async (cmd: string) => answers[cmd]?.()) as typeof invoke);
});

async function openSettings(atRules?: boolean) {
  const view = render(<SettingsDialog atRules={atRules} onClose={() => {}} onSaved={() => {}} />);
  await act(async () => {});
  return view;
}

const rulesBox = () => screen.getByRole("textbox", { hidden: true, name: "Rules for agents" }) as HTMLTextAreaElement;
const savedSettings = () => vi.mocked(invoke).mock.calls.filter(([c]) => c === "save_settings").map(([, args]) => (args as { settings: Record<string, unknown> }).settings);

test("opened at the rules, it scrolls to them and unfolds the update", async () => {
  const { container } = await openSettings(true);
  expect(scrolled).toHaveBeenCalledWith("rules-title", { block: "nearest" });
  expect(container.ownerDocument.querySelector("details.rules-update")?.hasAttribute("open")).toBe(true);
});

test("opened as usual, it neither scrolls nor unfolds the update", async () => {
  const { container } = await openSettings();
  expect(scrolled).not.toHaveBeenCalled();
  expect(container.ownerDocument.querySelector("details.rules-update")?.hasAttribute("open")).toBe(false);
});

test("a restore shows the old rules, and a later save sends them as the rules before the edit", async () => {
  await openSettings(true);
  fireEvent.click(screen.getByRole("button", { hidden: true, name: "Restore previous rules" }));
  await act(async () => fireEvent.click(screen.getByRole("button", { hidden: true, name: "Restore" })));
  expect(rulesBox().value).toBe("- Mine.");
  expect(savedSettings()).toEqual([]);
  fireEvent.click(screen.getByRole("switch", { hidden: true, name: "Keep this Mac awake" }));
  await act(async () => {});
  expect(savedSettings()).toEqual([expect.objectContaining({ rules: "- Mine.", rulesBeforeEdit: "- Mine.", keepAwake: false })]);
});

test("a restore before the settings load changes nothing, and the loaded rules show once they come", async () => {
  let load: (settings: typeof LOADED) => void = () => {};
  const loading = new Promise<typeof LOADED>((resolve) => (load = resolve));
  vi.mocked(invoke).mockImplementation((async (cmd: string) => (cmd === "get_settings" ? loading : answers[cmd]?.())) as typeof invoke);
  render(<SettingsDialog atRules onClose={() => {}} onSaved={() => {}} />);
  await act(async () => {});
  fireEvent.click(screen.getByRole("button", { hidden: true, name: "Restore previous rules" }));
  await act(async () => fireEvent.click(screen.getByRole("button", { hidden: true, name: "Restore" })));
  expect(rulesBox().value).toBe("");
  await act(async () => load(LOADED));
  expect(rulesBox().value).toBe("- Merged.");
  fireEvent.click(screen.getByRole("switch", { hidden: true, name: "Keep this Mac awake" }));
  await act(async () => {});
  expect(savedSettings()).toEqual([expect.objectContaining({ rules: "- Merged.", rulesBeforeEdit: "- Merged." })]);
});
