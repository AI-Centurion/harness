import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, expect, test, vi } from "vitest";
import { SettingsDialog } from "./settings";
import { playChime, setChimesOn } from "./app/useChimes";
import type { Persona } from "./util";
import { dictateInto, installSpeech } from "./test/speech";

// Settings → Personas, driven through the Settings dialog; what Save sends to save_settings is what a caller sees.

const persona = (over: Partial<Persona> = {}): Persona => ({ name: "dev", description: "Writes code", model: "opus", tools: "Bash", body: "Be brief.", role: "", ...over });
const judge = persona({ name: "judge", description: "Judges pull requests", model: "", tools: "", body: "Judge.", role: "judge" });

type Cache = { slot: string; bytes: number };
type Loaded = { personas: Persona[]; caches?: Cache[] | null; newer?: Record<string, Persona>; defaults?: Persona[]; allowed?: Record<string, string[]>; yours?: string[]; org?: string[] };

function load({ personas, caches = null, newer = {}, defaults = [], allowed = {}, yours = [], org = [] }: Loaded) {
  vi.mocked(invoke).mockImplementation(async (cmd: string) => {
    if (cmd === "get_settings")
      return {
        rules: "",
        model: "",
        relevant_prs_only: true,
        folders_location: "",
        notify_mac: true,
        auto_update: false,
        keep_awake: true,
        chimes: true,
        overnight_enabled: false,
        overnight_threshold: 70,
        tailnet_sharing: true,
        agents_at_once: 1,
        working_trees_total: 8,
        ram_gb: 16,
        free_disk_gb: 120,
        recommended_agents: 4,
        recommended_trees: 30,
        build_caches: caches,
        permission_mode: "",
        agent_mode: "json",
        automatic: false,
        trim_prompts: true,
        default_rules: "",
        production_rules: "",
        personas: { personas, newer },
        default_personas: defaults,
      };
    if (cmd === "get_plugins") return { org, yours, allowed };
    if (cmd === "list_claude_accounts" || cmd === "list_paused_claude_accounts") return [];
    if (cmd === "list_claude_account_thresholds") return {};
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
const rows = () => within(screen.getByRole("list", { hidden: true, name: "Personas" })).getAllByRole("listitem", { hidden: true });
const inPanel = (name: string | RegExp) => within(panel()).getByRole("button", { hidden: true, name });
const field = (name: string | RegExp) => within(panel()).getByLabelText(name) as HTMLInputElement;

// Clicks the dialog's own Save and returns what it sent.
async function saved() {
  const dialogSave = screen.getAllByRole("button", { hidden: true, name: "Save" }).at(-1)!;
  await act(async () => void fireEvent.click(dialogSave));
  const call = vi.mocked(invoke).mock.calls.find(([c]) => c === "save_settings");
  return call?.[1] as { personas: Persona[]; newerPending: string[]; pluginAllowed: Record<string, string[]>; workingTreesTotal: number };
}

test("lists each persona with its badge, description and newer note, and no Delete for Harness's own", async () => {
  await open({ personas: [persona(), judge, persona({ name: "" })], newer: { dev: persona({ body: "New." }) } });
  expect(rows().map((r) => r.textContent)).toEqual([
    "dev  Writes code (a newer default is available)OpenDelete",
    "judge Harness Judges pull requestsOpen",
    "(no name)  Writes codeOpenDelete",
  ]);
  expect(within(rows()[1]).queryByRole("button", { hidden: true, name: /Delete/ })).toBeNull();
});

test("shows nothing while the settings load", async () => {
  vi.mocked(invoke).mockImplementation(() => new Promise(() => {}));
  render(<SettingsDialog onClose={() => {}} onSaved={() => {}} />);
  await act(async () => {});
  expect(panel().textContent).toBe("");
});

test("Delete asks first; Cancel keeps the persona", async () => {
  await open({ personas: [persona(), persona({ name: "" })] });
  fireEvent.click(within(rows()[1]).getByRole("button", { hidden: true, name: "Delete" }));
  expect(rows()[1].textContent).toBe("Delete the persona with no name?DeleteCancel");
  fireEvent.click(within(rows()[1]).getByRole("button", { hidden: true, name: "Cancel" }));
  expect(rows()[1].textContent).toBe("(no name)  Writes codeOpenDelete");
  expect((await saved()).personas.map((p) => p.name)).toEqual(["dev", ""]);
});

test("Delete, confirmed, drops the persona and closes the open one", async () => {
  await open({ personas: [persona(), persona({ name: "ops" })] });
  fireEvent.click(within(rows()[0]).getByRole("button", { hidden: true, name: "Open" }));
  fireEvent.click(inPanel("Delete ops"));
  expect(rows()[1].textContent).toBe("Delete the persona ops?DeleteCancel");
  fireEvent.click(within(rows()[1]).getByRole("button", { hidden: true, name: "Delete" }));
  expect(rows()).toHaveLength(1);
  expect(within(panel()).queryByLabelText("Instructions for dev")).toBeNull();
  expect((await saved()).personas.map((p) => p.name)).toEqual(["dev"]);
});

test("Open edits a draft of the user's persona; Save puts it in the list", async () => {
  await open({ personas: [persona(), persona({ name: "ops" })] });
  const openButton = within(rows()[0]).getByRole("button", { hidden: true, name: "Open" });
  fireEvent.click(openButton);
  expect(openButton.getAttribute("aria-expanded")).toBe("true");
  expect((openButton as HTMLButtonElement).disabled).toBe(true);
  expect(field(/^Name/).readOnly).toBe(false);
  expect(within(panel()).getByText("Lower-case letters, digits and hyphens.")).toBeTruthy();
  expect(within(panel()).getByRole("option", { hidden: true, name: "No model of its own" })).toBeTruthy();
  fireEvent.change(field(/^Name/), { target: { value: "coder" } });
  fireEvent.change(within(panel()).getByRole("combobox", { hidden: true, name: /^Model/ }), { target: { value: "haiku" } });
  fireEvent.change(field(/^Description/), { target: { value: "Codes" } });
  fireEvent.change(field(/^Tools/), { target: { value: "Read" } });
  fireEvent.change(field("Instructions for coder"), { target: { value: "Go." } });
  fireEvent.click(inPanel("Save"));
  expect(within(panel()).queryByLabelText("Instructions for coder")).toBeNull();
  expect((await saved()).personas).toEqual([
    { name: "coder", description: "Codes", model: "haiku", tools: "Read", body: "Go.", role: "" },
    persona({ name: "ops" }),
  ]);
});

test("Cancel drops the draft", async () => {
  await open({ personas: [persona()] });
  fireEvent.click(inPanel("Open"));
  fireEvent.change(field("Instructions for dev"), { target: { value: "Changed." } });
  fireEvent.click(inPanel("Cancel"));
  expect(within(panel()).queryByLabelText("Instructions for dev")).toBeNull();
  expect((await saved()).personas).toEqual([persona()]);
});

test("Harness's own persona keeps its name and tools", async () => {
  await open({ personas: [judge, persona({ name: "x", tools: "" })] });
  fireEvent.click(within(rows()[0]).getByRole("button", { hidden: true, name: "Open" }));
  expect(field(/^Name/).readOnly).toBe(true);
  expect(within(panel()).getByText("Harness's own agents keep their names.")).toBeTruthy();
  expect(within(panel()).getByRole("option", { hidden: true, name: "Harness's default" })).toBeTruthy();
  expect(within(panel()).getByText(/^Tools: the Harness tools only\. Harness sets these/)).toBeTruthy();
  expect(within(panel()).queryByLabelText(/^Tools/)).toBeNull();
});

test("Harness's own persona shows the tools it has", async () => {
  await open({ personas: [{ ...judge, tools: "Read, Grep" }] });
  fireEvent.click(inPanel("Open"));
  expect(within(panel()).getByText(/^Tools: Read, Grep\. Harness sets these/)).toBeTruthy();
});

test("a renamed persona takes its plugins with it", async () => {
  await open({ personas: [persona(), persona({ name: "ops" })], allowed: { dev: ["p1"], ops: ["p2"] }, yours: ["p1", "p2"] });
  fireEvent.click(within(rows()[0]).getByRole("button", { hidden: true, name: "Open" }));
  fireEvent.change(field(/^Name/), { target: { value: "coder" } });
  fireEvent.click(inPanel("Save"));
  expect((await saved()).pluginAllowed).toEqual({ coder: ["p1"], ops: ["p2"] });
});

test("a persona saved under its own name keeps its plugins", async () => {
  await open({ personas: [persona()], allowed: { dev: ["p1"] }, yours: ["p1"] });
  fireEvent.click(inPanel("Open"));
  fireEvent.change(field(/^Description/), { target: { value: "Other" } });
  fireEvent.click(inPanel("Save"));
  const sent = await saved();
  expect(sent.pluginAllowed).toEqual({ dev: ["p1"] });
  expect(sent.personas[0].description).toBe("Other");
});

test("a renamed persona with no plugins gets none, and others keep theirs", async () => {
  await open({ personas: [persona(), persona({ name: "ops" })], allowed: { ops: ["p2"] }, yours: ["p2"] });
  fireEvent.click(within(rows()[0]).getByRole("button", { hidden: true, name: "Open" }));
  fireEvent.change(field(/^Name/), { target: { value: "coder" } });
  fireEvent.click(inPanel("Save"));
  expect((await saved()).pluginAllowed).toEqual({ coder: [], ops: ["p2"] });
});

test("Add persona opens a blank one, added to the end on Save", async () => {
  await open({ personas: [persona()], allowed: { "": ["p1"] }, yours: ["p1"] });
  fireEvent.click(inPanel("Add persona"));
  expect(field(/^Tools/).value).toBe("Bash, Read, Edit, Write, SendMessage");
  expect((within(panel()).getByRole("combobox", { hidden: true, name: /^Model/ }) as HTMLSelectElement).value).toBe("opus");
  fireEvent.change(field(/^Name/), { target: { value: "new" } });
  fireEvent.click(inPanel("Save"));
  const sent = await saved();
  expect(sent.personas).toEqual([persona(), { name: "new", description: "", model: "opus", tools: "Bash, Read, Edit, Write, SendMessage", body: "", role: "" }]);
  expect(sent.pluginAllowed).toEqual({ dev: [], new: [] });
});

test("Restore adds back the defaults that are missing", async () => {
  await open({ personas: [persona()], defaults: [persona(), judge, persona({ name: "triager", role: "triager" })] });
  fireEvent.click(inPanel("Restore judge, triager"));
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
  fireEvent.click(within(rows()[0]).getByRole("button", { hidden: true, name: "Open" }));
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
  fireEvent.click(inPanel("Open"));
  fireEvent.click(inPanel("Keep mine"));
  expect(within(panel()).queryByLabelText("The new default")).toBeNull();
  expect(field("Instructions for dev").value).toBe("Be brief.");
  const sent = await saved();
  expect(sent.personas).toEqual([persona()]);
  expect(sent.newerPending).toEqual([]);
});

test("General shows the recommendations, and the field and the slider both set the working trees' total", async () => {
  await open({ personas: [persona()] });
  expect(screen.getByText("recommended: RAM 16 GB / 4 = 4")).toBeTruthy();
  expect(screen.getByText("free disk space 120 GB / 4 GB = 30 working trees")).toBeTruthy();
  const total = screen.getByRole("spinbutton", { hidden: true, name: "Working trees" }) as HTMLInputElement;
  const slider = screen.getByRole("slider", { hidden: true, name: "Working trees in total" }) as HTMLInputElement;
  expect([slider.min, slider.max, slider.value]).toEqual(["4", "16", "8"]);
  expect(slider.style.getPropertyValue("--fill")).toBe("33.33333333333333%");
  fireEvent.change(slider, { target: { value: "12" } });
  expect(total.value).toBe("12");
  fireEvent.change(total, { target: { value: "5" } });
  expect(slider.value).toBe("5");
  expect(slider.getAttribute("aria-valuetext")).toBe("5 working trees");
  // Typing in the field caps it at 16 and reads what is not a number as 1.
  fireEvent.change(total, { target: { value: "40" } });
  expect(total.value).toBe("16");
  fireEvent.change(total, { target: { value: "x" } });
  expect(total.value).toBe("1");
  // Below 4 only while typing: the slider shows 4 meanwhile, and leaving the field makes it 4.
  expect(slider.value).toBe("4");
  fireEvent.blur(total);
  expect(total.value).toBe("4");
  const sent = await saved();
  expect(sent.workingTreesTotal).toBe(4);
});

test("General shows the build caches' total and each tree's, and nothing when there are none", async () => {
  const caches = [
    { slot: "wt-1", bytes: 2_500_000_000 },
    { slot: "wt-2-odd-yak", bytes: 1_250_000_000 },
  ];
  const text = /^Build caches take/;
  await open({ personas: [], caches });
  expect(screen.getByText(text).textContent).toBe(
    "Build caches take 3.8 GB (wt-1 2.5 GB, wt-2-odd-yak 1.3 GB). The caches of free working trees are cleared when free disk space falls below 10 GB.",
  );
  for (const none of [[], null]) {
    document.body.innerHTML = "";
    await open({ personas: [], caches: none });
    expect(screen.queryByText(text)).toBeNull();
  }
});

test("Keep this Mac awake is on and disabled while the settings load", async () => {
  vi.mocked(invoke).mockImplementation(() => new Promise(() => {}));
  render(<SettingsDialog onClose={() => {}} onSaved={() => {}} />);
  await act(async () => {});
  const box = screen.getByRole("checkbox", { hidden: true, name: "Keep this Mac awake while Harness is open" }) as HTMLInputElement;
  expect([box.checked, box.disabled]).toEqual([true, true]);
});

test("Keep this Mac awake shows the saved value and sends the one ticked", async () => {
  await open({ personas: [persona()] });
  const box = screen.getByRole("checkbox", { hidden: true, name: "Keep this Mac awake while Harness is open" }) as HTMLInputElement;
  expect([box.checked, box.disabled]).toEqual([true, false]);
  fireEvent.click(box);
  expect(box.checked).toBe(false);
  const sent = (await saved()) as unknown as { keepAwake: boolean };
  expect(sent.keepAwake).toBe(false);
});

const OVERNIGHT = "Improve idle projects overnight";
const overnightBox = () => screen.getByRole("checkbox", { hidden: true, name: OVERNIGHT }) as HTMLInputElement;
const overnightSlider = () => screen.getByRole("slider", { hidden: true, name: "Weekly usage limit for overnight work" }) as HTMLInputElement;

test("overnight work is off, at 70%, and disabled while the settings load", async () => {
  vi.mocked(invoke).mockImplementation(() => new Promise(() => {}));
  render(<SettingsDialog onClose={() => {}} onSaved={() => {}} />);
  await act(async () => {});
  expect([overnightBox().checked, overnightBox().disabled]).toEqual([false, true]);
  expect([overnightSlider().value, overnightSlider().disabled]).toEqual(["70", true]);
  expect(overnightSlider().closest("label")!.textContent).toBe("Below  70% weekly usage");
});

test("the overnight slider stays disabled while the switch is off, and Save sends both once it is on", async () => {
  await open({ personas: [persona()] });
  expect([overnightBox().checked, overnightBox().disabled, overnightSlider().disabled]).toEqual([false, false, true]);
  fireEvent.click(overnightBox());
  expect(overnightSlider().disabled).toBe(false);
  fireEvent.change(overnightSlider(), { target: { value: "45" } });
  expect(overnightSlider().getAttribute("aria-valuetext")).toBe("45% of the weekly limit");
  expect(overnightSlider().closest("label")!.textContent).toBe("Below  45% weekly usage");
  const sent = (await saved()) as unknown as { overnightEnabled: boolean; overnightThreshold: number };
  expect([sent.overnightEnabled, sent.overnightThreshold]).toEqual([true, 45]);
});

const CHIMES = "Play a sound when something needs you";

test("the sound switch is on and disabled while the settings load", async () => {
  vi.mocked(invoke).mockImplementation(() => new Promise(() => {}));
  render(<SettingsDialog onClose={() => {}} onSaved={() => {}} />);
  await act(async () => {});
  const box = screen.getByRole("checkbox", { hidden: true, name: CHIMES }) as HTMLInputElement;
  expect([box.checked, box.disabled]).toEqual([true, true]);
});

test("the sound switch shows the saved value, sends the one ticked, and silences the chime once saved", async () => {
  const context = vi.fn();
  vi.stubGlobal("AudioContext", context);
  setChimesOn(true);
  const onSaved = await open({ personas: [persona()] });
  const box = screen.getByRole("checkbox", { hidden: true, name: CHIMES }) as HTMLInputElement;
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

const SHARING = "Share Harness with the people you invite on your Tailscale network";

test("Sharing is on and disabled while the settings load", async () => {
  vi.mocked(invoke).mockImplementation(() => new Promise(() => {}));
  render(<SettingsDialog onClose={() => {}} onSaved={() => {}} />);
  await act(async () => {});
  const box = screen.getByRole("checkbox", { hidden: true, name: SHARING }) as HTMLInputElement;
  expect([box.checked, box.disabled]).toEqual([true, true]);
});

test("Sharing shows the saved value and sends the one ticked", async () => {
  await open({ personas: [persona()] });
  const box = screen.getByRole("checkbox", { hidden: true, name: SHARING }) as HTMLInputElement;
  expect([box.checked, box.disabled]).toEqual([true, false]);
  fireEvent.click(box);
  expect(box.checked).toBe(false);
  const sent = (await saved()) as unknown as { tailnetSharing: boolean };
  expect(sent.tailnetSharing).toBe(false);
});

test("the rules for agents and a persona's instructions take dictation", async () => {
  const removeSpeech = installSpeech();
  try {
    await open({ personas: [persona()] });
    const rules = screen.getByRole("textbox", { hidden: true, name: "Rules for agents" }) as HTMLTextAreaElement;
    dictateInto(rules, "Keep it short.");
    expect(rules.value).toBe("Keep it short.");
    fireEvent.click(inPanel("Open"));
    const body = field("Instructions for dev") as unknown as HTMLTextAreaElement;
    body.setSelectionRange(body.value.length, body.value.length);
    dictateInto(body, "Run the tests.");
    expect(body.value).toBe("Be brief. Run the tests.");
  } finally {
    removeSpeech();
  }
});
