// Settings saves each change as it is made: a click at once, typing after a pause or on Close.
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { SettingsDialog } from "./SettingsDialog";

const LOADED = {
  rules: "Mine.",
  default_rules: "Default.",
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
  work_view: false,
  theme: "dark",
  personas: { personas: [{ name: "dev", description: "", model: "", tools: "", body: "", role: "" }], newer: {} },
  default_personas: [],
};

// What each command answers, over the defaults; a test replaces one to delay or refuse it.
let answers: Record<string, () => unknown>;
const onClose = vi.fn();
const onSaved = vi.fn();

beforeEach(async () => {
  vi.useFakeTimers();
  onClose.mockReset();
  onSaved.mockReset();
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
    this.dispatchEvent(new Event("close"));
  };
  answers = {
    get_settings: () => LOADED,
    get_plugins: () => ({ org: [], yours: [], allowed: {} }),
    list_claude_accounts: () => [],
    list_paused_claude_accounts: () => [],
    list_claude_account_thresholds: () => ({}),
    whatsapp_status: () => ({ state: "unlinked", code: null, account: null, error: null }),
    inbox_conversations: () => [],
  };
  vi.mocked(invoke).mockImplementation((async (cmd: string) => answers[cmd]?.()) as typeof invoke);
  render(<SettingsDialog onClose={onClose} onSaved={onSaved} />);
  await act(async () => {});
});
afterEach(() => vi.useRealTimers());

const refuse = (error: string) => () => Promise.reject(error);
const sent = () => vi.mocked(invoke).mock.calls.filter(([c]) => c === "save_settings").map(([, args]) => (args as { settings: Record<string, unknown> }).settings);
const box = (name: string) => screen.getByRole("switch", { hidden: true, name }) as HTMLInputElement;
const rules = () => screen.getByRole("textbox", { hidden: true, name: "Rules for agents" }) as HTMLTextAreaElement;
const type = (text: string) => fireEvent.change(rules(), { target: { value: text } });
const press = (name: string) => act(async () => void fireEvent.click(screen.getByRole("button", { hidden: true, name })));
const tick = (name: string) => act(async () => void fireEvent.click(box(name)));

const AWAKE = "Keep this Mac awake";
const SYSTEM = "Show system project";
const WORK = "Show the Work group";
const SHORTCUTS = "Show keyboard shortcuts on buttons";

test("a tick is saved at once and applied, with the dialog still open and no Save in it", async () => {
  await tick(SYSTEM);
  expect(sent()).toMatchObject([{ showSystemProject: true }]);
  expect(onSaved).toHaveBeenCalledWith(expect.objectContaining({ show_system_project: true }));
  expect(onClose).not.toHaveBeenCalled();
  expect(screen.queryByRole("button", { hidden: true, name: "Save" })).toBeNull();
});

test("the keyboard shortcuts switch shows the saved value, and switching it off is saved and applied", async () => {
  expect([box(SHORTCUTS).checked, box(SHORTCUTS).disabled]).toEqual([true, false]);
  await tick(SHORTCUTS);
  expect(box(SHORTCUTS).checked).toBe(false);
  expect(sent()).toMatchObject([{ showShortcuts: false }]);
  expect(onSaved).toHaveBeenCalledWith(expect.objectContaining({ show_shortcuts: false }));
});

test("a save sends the rules as last stored, so untouched rules are not written back", async () => {
  await tick(SYSTEM);
  expect(sent()).toMatchObject([{ rules: "Mine.", rulesBeforeEdit: "Mine." }]);
});

test("edited rules are sent with the rules they replace", async () => {
  type("Mine, shorter.");
  await act(async () => void vi.advanceTimersByTime(600));
  expect(sent()).toMatchObject([{ rules: "Mine, shorter.", rulesBeforeEdit: "Mine." }]);
});

test("typing is saved once, after a pause", async () => {
  type("Mine. A");
  type("Mine. All");
  expect(sent()).toEqual([]);
  await act(async () => void vi.advanceTimersByTime(600));
  expect(sent()).toMatchObject([{ rules: "Mine. All" }]);
});

test("Close and Escape store what was typed just before", async () => {
  type("Short.");
  await press("Close");
  expect(sent()).toMatchObject([{ rules: "Short." }]);
  expect(onClose).toHaveBeenCalledTimes(1);

  type("Shorter.");
  const escape = new Event("cancel", { cancelable: true });
  await act(async () => void document.querySelector("dialog")!.dispatchEvent(escape));
  expect(sent().at(-1)).toMatchObject({ rules: "Shorter." });
  expect(onClose).toHaveBeenCalledTimes(2);
});

test("closing with nothing changed saves nothing", async () => {
  await press("Close");
  expect(sent()).toEqual([]);
  expect(onClose).toHaveBeenCalledTimes(1);
});

test("a tick that could not be saved goes back, with the error shown", async () => {
  answers.save_settings = refuse("disk full");
  await tick(AWAKE);
  expect(box(AWAKE).checked).toBe(true);
  expect(screen.getByRole("alert", { hidden: true }).textContent).toBe("disk full");
  expect(onSaved).not.toHaveBeenCalled();
});

test("text that could not be saved stays, and Close shows the error before it closes", async () => {
  answers.save_settings = refuse("disk full");
  type("Long text");
  await press("Close");
  expect(rules().value).toBe("Long text");
  expect(screen.getByText("disk full")).toBeTruthy();
  expect(onClose).not.toHaveBeenCalled();
  await press("Close");
  expect(onClose).toHaveBeenCalledTimes(1);
});

test("a change made while another is being saved is sent after it, and outlives its failure", async () => {
  let fail!: (e: string) => void;
  answers.save_settings = () => new Promise((_, reject) => (fail = reject));
  await tick(AWAKE);
  await tick(SYSTEM);
  expect(sent()).toHaveLength(1);
  answers.save_settings = () => undefined;
  await act(async () => fail("disk full"));
  expect(sent()).toHaveLength(2);
  expect(sent()[1]).toMatchObject({ keepAwake: true, showSystemProject: true });
  expect([box(AWAKE).checked, box(SYSTEM).checked]).toEqual([true, true]);
});

test("the Work group's own save, answered late, keeps a change made meanwhile and sends nothing more", async () => {
  let done!: () => void;
  answers.set_work_view = () => new Promise<void>((resolve) => (done = resolve));
  await tick(WORK);
  await tick(AWAKE);
  await act(async () => done());
  expect([box(WORK).checked, box(AWAKE).checked]).toEqual([true, false]);
  expect(sent()).toHaveLength(1);
});

test("a persona the back end refuses stays open as typed, and the list keeps the old one", async () => {
  answers.save_settings = refuse("A persona needs a name");
  await press("Open dev");
  fireEvent.change(screen.getByLabelText("Name"), { target: { value: "" } });
  await press("Save");
  expect((screen.getByLabelText("Name") as HTMLInputElement).value).toBe("");
  expect(screen.getByText("A persona needs a name")).toBeTruthy();
  await press("Cancel");
  expect(screen.getByRole("button", { hidden: true, name: "Open dev" })).toBeTruthy();
});

test("Reset to default asks before it replaces the rules", async () => {
  await press("Reset to default");
  await press("Cancel");
  expect([rules().value, sent().length]).toEqual(["Mine.", 0]);
  await press("Reset to default");
  await press("Replace");
  expect(rules().value).toBe("Default.");
  expect(sent()).toMatchObject([{ rules: "Default." }]);
  expect((screen.getByRole("button", { hidden: true, name: "Reset to default" }) as HTMLButtonElement).disabled).toBe(true);
});

test("settings that could not be loaded show the error, and the dialog still closes", async () => {
  answers.get_settings = refuse("no database");
  cleanup();
  render(<SettingsDialog onClose={onClose} onSaved={onSaved} />);
  await act(async () => {});
  expect(screen.getAllByRole("alert", { hidden: true }).map((a) => a.textContent)).toContain("no database");
  await press("Close");
  expect(onClose).toHaveBeenCalledTimes(1);
});
