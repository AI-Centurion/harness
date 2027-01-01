import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, expect, test, vi } from "vitest";
import { SettingsDialog } from "./settings";
import { playChime, setChimesOn } from "./app/useChimes";
import type { Persona } from "./util";
import { dictateInto, installSpeech } from "./test/speech";

// Settings → Personas, driven through the Settings dialog; what the dialog sends to save_settings is what a caller sees.

const persona = (over: Partial<Persona> = {}): Persona => ({ name: "dev", description: "Writes code", model: "opus", tools: "Bash", body: "Be brief.", role: "", ...over });
const judge = persona({ name: "judge", description: "Judges pull requests", model: "", tools: "", body: "Judge.", role: "judge" });

const RELAY_SET_UP = {
  relay: { state: "connected", error: null, retryIn: null },
  relayOrigin: "https://harness-relay.x.workers.dev",
  ownRelay: { account: "Will's Account", signingIn: false, error: null, signInNeeded: false },
};

type Loaded = { personas: Persona[]; newer?: Record<string, Persona>; defaults?: Persona[]; allowed?: Record<string, string[]>; yours?: string[]; org?: string[] };

function load({ personas, newer = {}, defaults = [], allowed = {}, yours = [], org = [] }: Loaded) {
  vi.mocked(invoke).mockImplementation(async (cmd: string) => {
    if (cmd === "get_settings")
      return {
        rules: "",
        relevant_prs_only: true,
        folders_location: "",
        notify_mac: true,
        auto_update: false,
        keep_awake: true,
        chimes: true,
        show_shortcuts: true,
        overnight_enabled: false,
        overnight_threshold: 70,
        sharing: true,
        agents_at_once: 1,
        working_trees_total: 8,
        ram_gb: 16,
        free_disk_gb: 120,
        recommended_agents: 4,
        recommended_trees: 30,
        automatic: false,
        trim_prompts: true,
        default_rules: "",
        production_rules: "",
        personas: { personas, newer },
        default_personas: defaults,
      };
    if (cmd === "remote_access") return RELAY_SET_UP;
    if (cmd === "project_repositories" || cmd === "repositories_with_own_claude_token") return [];
    if (cmd === "get_plugins") return { org, yours, allowed };
    if (cmd === "list_claude_accounts" || cmd === "list_paused_claude_accounts") return [];
    if (cmd === "list_claude_account_thresholds") return {};
    if (cmd === "whatsapp_status") return { state: "unlinked", code: null, account: null, error: null };
    if (cmd === "inbox_conversations") return [];
    return undefined;
  });
}

beforeEach(() => {
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
    this.dispatchEvent(new Event("close"));
  };
});

async function open(loaded: Loaded) {
  load(loaded);
  const onSaved = vi.fn();
  render(<SettingsDialog onClose={() => {}} onSaved={onSaved} />);
  await act(async () => {});
  return onSaved;
}

const panel = () => document.getElementById(screen.getByRole("tab", { hidden: true, name: "Personas" }).getAttribute("aria-controls")!)!;
const listed = () => within(panel()).queryAllByRole("button", { hidden: true, name: /^Open / }).map((b) => b.closest(".settings-line")!.textContent);
const inPanel = (name: string | RegExp) => within(panel()).getByRole("button", { hidden: true, name });
const field = (name: string | RegExp) => within(panel()).getByLabelText(name) as HTMLInputElement;

type Sent = { personas: Persona[]; newerPending: string[]; pluginAllowed: Record<string, string[]>; workingTreesTotal: number };

// Closes the dialog, which stores what was typed just before, and returns the last values sent; undefined when none were.
async function saved() {
  await act(async () => void fireEvent.click(screen.getByRole("button", { hidden: true, name: "Close" })));
  return (vi.mocked(invoke).mock.calls.filter(([c]) => c === "save_settings").at(-1)?.[1] as { settings: Sent } | undefined)?.settings as Sent;
}

const openPersona = (name: string) => fireEvent.click(inPanel(`Open ${name}`));
const savePersona = () => act(async () => void fireEvent.click(inPanel("Save")));

test("lists the user's personas and Harness's own apart, each with its model, description and newer note", async () => {
  await open({ personas: [judge, persona(), persona({ name: "" })], newer: { dev: persona({ body: "New." }) } });
  expect(listed()).toEqual(["devWrites code (a newer default is available)opus", "(no name)Writes codeopus", "judgeJudges pull requests"]);
});

test("shows nothing while the settings load", async () => {
  vi.mocked(invoke).mockImplementation(() => new Promise(() => {}));
  render(<SettingsDialog onClose={() => {}} onSaved={() => {}} />);
  await act(async () => {});
  expect(panel().textContent).toBe("");
});

const confirmDelete = (question: string, answer: "Delete" | "Cancel") =>
  fireEvent.click(within(within(panel()).getByText(question).closest<HTMLElement>(".settings-line")!).getByRole("button", { hidden: true, name: answer }));

test("Delete asks first; Cancel keeps the persona", async () => {
  await open({ personas: [persona(), persona({ name: "" })] });
  openPersona("(no name)");
  fireEvent.click(inPanel("Delete"));
  confirmDelete("Delete the persona with no name?", "Cancel");
  expect(within(panel()).queryByText("Delete the persona with no name?")).toBeNull();
  fireEvent.click(inPanel("All personas"));
  expect(listed()).toHaveLength(2);
  expect(await saved()).toBeUndefined();
});

test("Delete, confirmed, drops the persona and goes back to the list", async () => {
  await open({ personas: [persona(), persona({ name: "ops" })] });
  openPersona("ops");
  fireEvent.click(inPanel("Delete"));
  confirmDelete("Delete the persona ops?", "Delete");
  expect(listed()).toEqual(["devWrites codeopus"]);
  expect((await saved()).personas.map((p) => p.name)).toEqual(["dev"]);
});

test("Open edits a draft of the user's persona; Save puts it in the list", async () => {
  await open({ personas: [persona(), persona({ name: "ops" })] });
  openPersona("dev");
  expect(field("Name").readOnly).toBe(false);
  expect(within(panel()).getByRole("option", { hidden: true, name: "No model of its own" })).toBeTruthy();
  fireEvent.change(field("Name"), { target: { value: "coder" } });
  fireEvent.change(within(panel()).getByRole("combobox", { hidden: true, name: /^Model/ }), { target: { value: "haiku" } });
  fireEvent.change(field("Description"), { target: { value: "Codes" } });
  fireEvent.change(field("Tools"), { target: { value: "Read" } });
  fireEvent.change(field("Instructions for coder"), { target: { value: "Go." } });
  await savePersona();
  expect(within(panel()).queryByLabelText("Instructions for coder")).toBeNull();
  expect((await saved()).personas).toEqual([
    { name: "coder", description: "Codes", model: "haiku", tools: "Read", body: "Go.", role: "" },
    persona({ name: "ops" }),
  ]);
});

test("Cancel drops the draft", async () => {
  await open({ personas: [persona()] });
  openPersona("dev");
  fireEvent.change(field("Instructions for dev"), { target: { value: "Changed." } });
  fireEvent.click(inPanel("Cancel"));
  expect(within(panel()).queryByLabelText("Instructions for dev")).toBeNull();
  expect(await saved()).toBeUndefined();
});

test("Harness's own persona keeps its name and tools", async () => {
  await open({ personas: [judge, persona({ name: "x", tools: "" })] });
  openPersona("judge");
  expect(field("Name").readOnly).toBe(true);
  expect(within(panel()).queryByRole("button", { hidden: true, name: "Delete" })).toBeNull();
  expect(within(panel()).getByRole("option", { hidden: true, name: "Harness's default" })).toBeTruthy();
  expect([field("Tools").readOnly, field("Tools").value, field("Tools").placeholder]).toEqual([true, "", "The Harness tools only"]);
});

test("Harness's own persona shows the tools it has", async () => {
  await open({ personas: [{ ...judge, tools: "Read, Grep" }] });
  openPersona("judge");
  expect(field("Tools").value).toBe("Read, Grep");
});

test("a renamed persona takes its plugins with it", async () => {
  await open({ personas: [persona(), persona({ name: "ops" })], allowed: { dev: ["p1"], ops: ["p2"] }, yours: ["p1", "p2"] });
  openPersona("dev");
  fireEvent.change(field("Name"), { target: { value: "coder" } });
  await savePersona();
  expect((await saved()).pluginAllowed).toEqual({ coder: ["p1"], ops: ["p2"] });
});

test("a persona saved under its own name keeps its plugins", async () => {
  await open({ personas: [persona()], allowed: { dev: ["p1"] }, yours: ["p1"] });
  openPersona("dev");
  fireEvent.change(field("Description"), { target: { value: "Other" } });
  await savePersona();
  const sent = await saved();
  expect(sent.pluginAllowed).toEqual({ dev: ["p1"] });
  expect(sent.personas[0].description).toBe("Other");
});

test("a renamed persona with no plugins gets none, and others keep theirs", async () => {
  await open({ personas: [persona(), persona({ name: "ops" })], allowed: { ops: ["p2"] }, yours: ["p2"] });
  openPersona("dev");
  fireEvent.change(field("Name"), { target: { value: "coder" } });
  await savePersona();
  expect((await saved()).pluginAllowed).toEqual({ coder: [], ops: ["p2"] });
});

test("Add persona opens a blank one, added to the end on Save", async () => {
  await open({ personas: [persona()], allowed: { "": ["p1"] }, yours: ["p1"] });
  fireEvent.click(inPanel("Add persona"));
  expect(field("Tools").value).toBe("Bash, Read, Edit, Write, SendMessage");
  expect((within(panel()).getByRole("combobox", { hidden: true, name: /^Model/ }) as HTMLSelectElement).value).toBe("opus");
  fireEvent.change(field("Name"), { target: { value: "new" } });
  await savePersona();
  const sent = await saved();
  expect(sent.personas).toEqual([persona(), { name: "new", description: "", model: "opus", tools: "Bash, Read, Edit, Write, SendMessage", body: "", role: "" }]);
  expect(sent.pluginAllowed).toEqual({ dev: [], new: [] });
});

test("Restore adds back the defaults that are missing", async () => {
  await open({ personas: [persona()], defaults: [persona(), judge, persona({ name: "triager", role: "triager" })] });
  fireEvent.click(inPanel("Restore 2 defaults"));
  expect(within(panel()).queryByRole("button", { hidden: true, name: /^Restore/ })).toBeNull();
  expect((await saved()).personas.map((p) => p.name)).toEqual(["dev", "judge", "triager"]);
});

test("no Restore when every default is there", async () => {
  await open({ personas: [persona()], defaults: [persona()] });
  expect(within(panel()).queryByRole("button", { hidden: true, name: /^Restore/ })).toBeNull();
});

test("a newer default is shown with the persona; Use the new default takes it", async () => {
  const newer = persona({ description: "New desc", model: "", tools: "", body: "New body." });
  await open({ personas: [persona(), persona({ name: "ops" })], newer: { dev: newer, ops: persona({ name: "ops", body: "o" }) } });
  openPersona("dev");
  expect((within(panel()).getByLabelText("The new default") as HTMLTextAreaElement).value).toBe(
    "Description: New desc\nModel: No model of its own\nTools: Every tool\n\nNew body.",
  );
  fireEvent.click(inPanel("Use the new default"));
  expect(field("Instructions for dev").value).toBe("New body.");
  expect(within(panel()).queryByLabelText("The new default")).toBeNull();
  const sent = await saved();
  expect(sent.personas).toEqual([newer, persona({ name: "ops" })]);
  expect(sent.newerPending).toEqual(["ops"]);
});

test("Keep mine drops the newer default and keeps the user's copy", async () => {
  await open({ personas: [persona()], newer: { dev: persona({ body: "New." }) } });
  openPersona("dev");
  fireEvent.click(inPanel("Keep mine"));
  expect(within(panel()).queryByLabelText("The new default")).toBeNull();
  expect(field("Instructions for dev").value).toBe("Be brief.");
  const sent = await saved();
  expect(sent.personas).toEqual([persona()]);
  expect(sent.newerPending).toEqual([]);
});

test("Limits shows the recommendations, and the slider sets the working trees' total", async () => {
  await open({ personas: [persona()] });
  fireEvent.click(screen.getByRole("tab", { name: "Limits" }));
  const page = within(screen.getByRole("tabpanel", { name: "Limits" }));
  expect(page.getByText("Recommended for 16 GB of memory").closest(".settings-line")!.textContent).toBe("Recommended for 16 GB of memory4");
  expect(page.getByText("Recommended for 120 GB of free disk space").closest(".settings-line")!.textContent).toBe("Recommended for 120 GB of free disk space30");
  const slider = page.getByRole("slider", { name: "Working trees" }) as HTMLInputElement;
  expect([slider.min, slider.max, slider.value]).toEqual(["4", "16", "8"]);
  fireEvent.change(slider, { target: { value: "12" } });
  expect(slider.getAttribute("aria-valuetext")).toBe("12 working trees");
  expect((await saved()).workingTreesTotal).toBe(12);
});

test("a plugin of the user's is turned on for one persona; the organization's cannot be changed", async () => {
  await open({ personas: [persona(), judge], yours: ["mine"], org: ["theirs"] });
  expect(within(panel()).getByText("On for 0 of 2")).toBeTruthy();
  expect(within(panel()).queryByRole("button", { hidden: true, name: "Change who gets theirs" })).toBeNull();
  fireEvent.click(inPanel("Change who gets mine"));
  fireEvent.click(inPanel("dev"));
  expect(inPanel("dev").getAttribute("aria-pressed")).toBe("true");
  expect(within(panel()).getByText("On for 1 of 2")).toBeTruthy();
  expect((await saved()).pluginAllowed).toEqual({ dev: ["mine"], judge: [] });
});

test("Keep this Mac awake is on and disabled while the settings load", async () => {
  vi.mocked(invoke).mockImplementation(() => new Promise(() => {}));
  render(<SettingsDialog onClose={() => {}} onSaved={() => {}} />);
  await act(async () => {});
  const box = screen.getByRole("switch", { hidden: true, name: "Keep this Mac awake" }) as HTMLInputElement;
  expect([box.checked, box.disabled]).toEqual([true, true]);
});

test("Keep this Mac awake shows the saved value and sends the one ticked", async () => {
  await open({ personas: [persona()] });
  const box = screen.getByRole("switch", { hidden: true, name: "Keep this Mac awake" }) as HTMLInputElement;
  expect([box.checked, box.disabled]).toEqual([true, false]);
  fireEvent.click(box);
  expect(box.checked).toBe(false);
  const sent = (await saved()) as unknown as { keepAwake: boolean };
  expect(sent.keepAwake).toBe(false);
});

const OVERNIGHT = "Improve idle projects";
const overnightBox = () => screen.getByRole("switch", { hidden: true, name: OVERNIGHT }) as HTMLInputElement;
const overnightSlider = () => screen.getByRole("slider", { hidden: true, name: "Weekly usage limit for overnight work" }) as HTMLInputElement;

test("overnight work is off, at 70%, and disabled while the settings load", async () => {
  vi.mocked(invoke).mockImplementation(() => new Promise(() => {}));
  render(<SettingsDialog onClose={() => {}} onSaved={() => {}} />);
  await act(async () => {});
  expect([overnightBox().checked, overnightBox().disabled]).toEqual([false, true]);
  expect([overnightSlider().value, overnightSlider().disabled]).toEqual(["70", true]);
  expect(overnightSlider().parentElement!.textContent).toBe("70% of weekly usage");
});

test("the overnight slider stays disabled while the switch is off, and both are sent once it is on", async () => {
  await open({ personas: [persona()] });
  expect([overnightBox().checked, overnightBox().disabled, overnightSlider().disabled]).toEqual([false, false, true]);
  fireEvent.click(overnightBox());
  expect(overnightSlider().disabled).toBe(false);
  fireEvent.change(overnightSlider(), { target: { value: "45" } });
  expect(overnightSlider().getAttribute("aria-valuetext")).toBe("45% of the weekly limit");
  expect(overnightSlider().parentElement!.textContent).toBe("45% of weekly usage");
  const sent = (await saved()) as unknown as { overnightEnabled: boolean; overnightThreshold: number };
  expect([sent.overnightEnabled, sent.overnightThreshold]).toEqual([true, 45]);
});

const CHIMES = "Sound when something needs you";

test("the sound switch is on and disabled while the settings load", async () => {
  vi.mocked(invoke).mockImplementation(() => new Promise(() => {}));
  render(<SettingsDialog onClose={() => {}} onSaved={() => {}} />);
  await act(async () => {});
  const box = screen.getByRole("switch", { hidden: true, name: CHIMES }) as HTMLInputElement;
  expect([box.checked, box.disabled]).toEqual([true, true]);
  const shortcuts = screen.getByRole("switch", { hidden: true, name: "Show keyboard shortcuts on buttons" }) as HTMLInputElement;
  expect([shortcuts.checked, shortcuts.disabled]).toEqual([true, true]);
});

test("the sound switch shows the saved value, sends the one ticked, and silences the chime once saved", async () => {
  const context = vi.fn();
  vi.stubGlobal("AudioContext", context);
  setChimesOn(true);
  const onSaved = await open({ personas: [persona()] });
  const box = screen.getByRole("switch", { hidden: true, name: CHIMES }) as HTMLInputElement;
  expect([box.checked, box.disabled]).toEqual([true, false]);
  fireEvent.click(box);
  const sent = (await saved()) as unknown as { chimes: boolean };
  expect(sent.chimes).toBe(false);
  expect(onSaved).toHaveBeenCalled();
  await playChime(1);
  expect(context).not.toHaveBeenCalled();
  setChimesOn(true);
  vi.unstubAllGlobals();
});

const SHARING = "Remote Harness sharing";

test("Sharing is on and disabled while the settings load", async () => {
  vi.mocked(invoke).mockImplementation(() => new Promise(() => {}));
  render(<SettingsDialog onClose={() => {}} onSaved={() => {}} />);
  await act(async () => {});
  const box = screen.getByRole("switch", { hidden: true, name: SHARING }) as HTMLInputElement;
  expect([box.checked, box.disabled]).toEqual([true, true]);
});

test("Sharing shows the saved value and sends the one ticked", async () => {
  await open({ personas: [persona()] });
  const box = screen.getByRole("switch", { hidden: true, name: SHARING }) as HTMLInputElement;
  expect([box.checked, box.disabled]).toEqual([true, false]);
  fireEvent.click(box);
  expect(box.checked).toBe(false);
  const sent = (await saved()) as unknown as { sharing: boolean };
  expect(sent.sharing).toBe(false);
});

test("the rules for agents and a persona's instructions take dictation", async () => {
  const removeSpeech = installSpeech();
  try {
    await open({ personas: [persona()] });
    const rules = screen.getByRole("textbox", { hidden: true, name: "Rules for agents" }) as HTMLTextAreaElement;
    dictateInto(rules, "Keep it short.");
    expect(rules.value).toBe("Keep it short.");
    openPersona("dev");
    const body = field("Instructions for dev") as unknown as HTMLTextAreaElement;
    body.setSelectionRange(body.value.length, body.value.length);
    dictateInto(body, "Run the tests.");
    expect(body.value).toBe("Be brief. Run the tests.");
  } finally {
    removeSpeech();
  }
});
