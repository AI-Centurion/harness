import type { ComponentType, ReactNode } from "react";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { expect, test, vi } from "vitest";
import { LogView } from "./log";
import { MeContext, OWNER } from "./sharing";
import { dragDialog } from "./util";

// `transcript_log`'s answer for a transcript with no lines.
const EMPTY_LOG = { entries: [], start: 0, end: 0 };
// Lets the invokes settle and React re-render.
const settle = () => act(async () => {});
const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd);

// A queue worker's page: its pane `pane`, run in a terminal (`terminal` kind) or in the background (`json:` pane).
function view({ pane = "%7", kind = "terminal", terminal = false, conversation = false, compacting = false, agentName = null as string | null, tokens = 50_000 as number | null, contextWindow = 200_000 as number | null, wrapper = undefined as ComponentType<{ children: ReactNode }> | undefined } = {}) {
  const onTerminal = vi.fn(async () => {});
  const onTranscript = vi.fn();
  const page = (terminal: boolean) => (
    <LogView
      sessionId="s1"
      transcript="s1"
      agent={{ name: "Fix it", agentName, working: false, compacting, pane, persona: "dev", model: "claude-opus-4", tokens, contextWindow }}
      conversation={conversation}
      onTerminal={onTerminal}
      handoff={{ id: 12, kind, folder: "/tmp/f" }}
      terminal={terminal}
      onTranscript={onTranscript}
      itemId={12}
    />
  );
  const { rerender } = render(page(terminal), { wrapper });
  // What MainPane does on `onTranscript`: hides the terminal.
  const closeTerminal = () => rerender(page(false));
  return { onTerminal, onTranscript, closeTerminal };
}

test("persona, model, tokens and the tabs share one row, with no Back to JSON button", () => {
  view();
  const bar = screen.getByRole("tablist", { name: "Agent view" }).parentElement!;
  expect(bar.className).toBe("log-bar");
  expect(bar.textContent).toContain("Persona: dev");
  const model = within(bar).getByRole("combobox", { name: "Model" }) as HTMLSelectElement;
  expect([model.value, model.selectedOptions[0].textContent, model.disabled, model.title]).toEqual(["opus", "opus-4", true, "In its terminal, type /model."]);
  expect(bar.textContent).toContain("50k");
  expect(screen.getAllByRole("tab").map((t) => t.textContent)).toEqual(["Transcript", "Terminal", "Raw prompt"]);
  expect(screen.queryByRole("button", { name: "Back to JSON" })).toBeNull();
});

test("a conversation Claude Code is compacting shows Compacting… after its last reply, and none once it is done", async () => {
  const reply = { key: "t:0", time: null, kind: "text", text: "Done." };
  vi.mocked(invoke).mockImplementation(async (cmd: string) => (cmd === "transcript_log" ? { entries: [reply], start: 0, end: 1 } : undefined));
  view({ conversation: true, compacting: true });
  await settle();
  expect(screen.getByText("Compacting…").querySelector("[aria-label='Working']")).toBeTruthy();
  vi.mocked(invoke).mockReset();
});

test("a conversation not compacting is idle after its last reply", async () => {
  const reply = { key: "t:0", time: null, kind: "text", text: "Done." };
  vi.mocked(invoke).mockImplementation(async (cmd: string) => (cmd === "transcript_log" ? { entries: [reply], start: 0, end: 1 } : undefined));
  view({ conversation: true });
  await settle();
  expect(screen.getByText("Done.")).toBeTruthy();
  expect(screen.queryByText("Compacting…")).toBeNull();
  expect(screen.queryByRole("img", { name: "Working" })).toBeNull();
  vi.mocked(invoke).mockReset();
});

test("a queue worker shows a robot head", () => {
  view();
  expect(screen.getByRole("img", { name: "Queue worker" })).toBeTruthy();
  expect(screen.queryByRole("img", { name: "Chat" })).toBeNull();
});

test("a conversation shows a chat bubble", () => {
  view({ conversation: true });
  expect(screen.getByRole("img", { name: "Chat" })).toBeTruthy();
  expect(screen.queryByRole("img", { name: "Queue worker" })).toBeNull();
});

test("a conversation's chat bubble names its agent, as a queue worker's robot head does", () => {
  view({ conversation: true, agentName: "calm-lynx" });
  expect(screen.getByRole("img", { name: "Chat, calm-lynx" }).querySelector("title")?.textContent).toBe("Chat, calm-lynx");
});

test("Transcript, while the agent is in a terminal, moves it back to the background and closes the terminal", async () => {
  const { onTranscript, closeTerminal } = view({ terminal: true });
  fireEvent.click(screen.getByRole("tab", { name: "Transcript" }));
  expect(calls("back_to_json")).toEqual([["back_to_json", { id: 12 }]]);
  await settle();
  expect(onTranscript).toHaveBeenCalledTimes(1);
  closeTerminal();
  expect(screen.getByRole("tab", { name: "Transcript" }).getAttribute("aria-selected")).toBe("true");
});

test("Raw prompt, while the agent is in a terminal, moves it back too", async () => {
  const { onTranscript, closeTerminal } = view({ terminal: true });
  fireEvent.click(screen.getByRole("tab", { name: "Raw prompt" }));
  expect(calls("back_to_json")).toEqual([["back_to_json", { id: 12 }]]);
  await settle();
  expect(onTranscript).toHaveBeenCalledTimes(1);
  closeTerminal();
  expect(screen.getByRole("tab", { name: "Raw prompt" }).getAttribute("aria-selected")).toBe("true");
});

test("Raw prompt shows the request before and after trimming side by side, cut lines left and added lines right", async () => {
  const rows = [
    { kind: "same", before: "kept", after: "kept", source: "Claude Code's own" },
    { kind: "cut", before: "cut" },
    { kind: "added", after: "added", source: "First message" },
  ];
  const diff = { kind: "copies", beforeCharacters: 8, afterCharacters: 11, rows };
  vi.mocked(invoke).mockImplementation(async (cmd: string) => (cmd === "raw_prompt" ? diff : cmd === "transcript_log" ? EMPTY_LOG : undefined));
  view({ pane: "json:fix-it", kind: "json" });
  fireEvent.click(screen.getByRole("tab", { name: "Raw prompt" }));
  await settle();
  const raw = screen.getByLabelText("Raw prompt");
  expect(raw.querySelector(".prompt-before.cut")?.textContent).toBe("cut");
  expect(raw.querySelector(".prompt-after.added")?.textContent).toBe("First messageadded");
  expect([...raw.querySelectorAll(".prompt-source")].map((s) => s.textContent)).toEqual(["Claude Code's own", "First message"]);
  vi.mocked(invoke).mockReset();
});

test("Raw prompt says why there are no copies above the rebuilt text", async () => {
  const answer = { kind: "noCopies", reason: "It ran on GitHub.", text: "# Harness" };
  vi.mocked(invoke).mockImplementation(async (cmd: string) => (cmd === "raw_prompt" ? answer : cmd === "transcript_log" ? EMPTY_LOG : undefined));
  view({ pane: "json:fix-it", kind: "json" });
  fireEvent.click(screen.getByRole("tab", { name: "Raw prompt" }));
  await settle();
  const raw = screen.getByLabelText("Raw prompt");
  expect(raw.querySelector(".raw-prompt-note")?.textContent).toContain("It ran on GitHub.");
  expect(raw.querySelector("pre")?.textContent).toBe("# Harness");
  vi.mocked(invoke).mockReset();
});

test("Raw prompt shows the error when the prompt cannot be read, and Loading until it is", async () => {
  let fail: (e: unknown) => void = () => {};
  vi.mocked(invoke).mockImplementation((cmd: string) => (cmd === "raw_prompt" ? new Promise((_, reject) => (fail = reject)) : Promise.resolve(cmd === "transcript_log" ? EMPTY_LOG : undefined)));
  view({ pane: "json:fix-it", kind: "json" });
  fireEvent.click(screen.getByRole("tab", { name: "Raw prompt" }));
  await settle();
  const raw = screen.getByLabelText("Raw prompt");
  expect(raw.getAttribute("tabindex")).toBe("0");
  expect(raw.querySelector(".muted")?.textContent).toBe("Loading…");
  await act(async () => fail("This queue item no longer exists."));
  expect(raw.querySelector(".error")?.textContent).toBe("This queue item no longer exists.");
  expect(raw.querySelector(".muted")).toBeNull();
  vi.mocked(invoke).mockReset();
});

test("the Raw prompt tab shows the starting prompt's size before it is opened, and the trimmed sizes once it is", async () => {
  const size = { saved: true, sources: [{ name: "Rules file", characters: 19_113, lines: 259 }] };
  const diff = { kind: "copies", beforeCharacters: 1363, afterCharacters: 1087, rows: [] };
  vi.mocked(invoke).mockImplementation(async (cmd: string) => (cmd === "prompt_size" ? size : cmd === "raw_prompt" ? diff : cmd === "transcript_log" ? EMPTY_LOG : undefined));
  view({ pane: "json:fix-it", kind: "json" });
  await settle();
  const tab = screen.getByRole("tab", { name: "Raw prompt" });
  expect(tab.textContent).toBe("Raw prompt20k");
  expect(calls("raw_prompt")).toEqual([]);
  expect([...document.querySelectorAll(".log-tab-menu option")].map((o) => o.textContent)).toEqual(["Transcript", "Terminal", "Raw prompt · 20k"]);
  expect(screen.getByRole("tooltip").querySelector(".prompt-size-trimmed")).toBeNull();
  fireEvent.click(tab);
  await settle();
  expect(screen.getByRole("tooltip").querySelector(".prompt-size-trimmed")?.textContent).toBe("First request before trimming: 1,363 characters · After: 1,087");
  expect(document.querySelector(".raw-prompt .prompt-size")).toBeNull();
  vi.mocked(invoke).mockReset();
});

test("Raw prompt is hidden from a guest on a conversation, and shown on a task", () => {
  const guest = ({ children }: { children: ReactNode }) => <MeContext value={{ ...OWNER, access: "guest" }}>{children}</MeContext>;
  view({ conversation: true, wrapper: guest });
  expect(screen.queryByRole("tab", { name: "Raw prompt" })).toBeNull();
  cleanup();
  view({ wrapper: guest });
  expect(screen.getByRole("tab", { name: "Raw prompt" })).toBeTruthy();
});

test("a failed move back keeps the terminal and shows the error", async () => {
  vi.mocked(invoke).mockImplementation(async (cmd: string) => {
    if (cmd === "back_to_json") throw "The agent did not stop.";
    if (cmd === "transcript_log") return EMPTY_LOG;
  });
  const { onTranscript } = view({ terminal: true });
  fireEvent.click(screen.getByRole("tab", { name: "Transcript" }));
  await settle();
  expect(onTranscript).not.toHaveBeenCalled();
  expect(screen.getByText(/The agent did not stop\./)).toBeTruthy();
  vi.mocked(invoke).mockReset();
});

test("Transcript only switches tabs for an agent in the background", async () => {
  const { onTranscript } = view({ pane: "json:fix-it", kind: "json" });
  fireEvent.click(screen.getByRole("tab", { name: "Raw prompt" }));
  fireEvent.click(screen.getByRole("tab", { name: "Transcript" }));
  await settle();
  expect(calls("back_to_json")).toEqual([]);
  expect(onTranscript).toHaveBeenCalledTimes(2);
});

test("Terminal moves a background agent into a terminal", async () => {
  vi.mocked(invoke).mockImplementation(async (cmd: string) => (cmd === "open_in_terminal" ? "%9" : cmd === "transcript_log" ? EMPTY_LOG : undefined));
  const { onTerminal } = view({ pane: "json:fix-it", kind: "json" });
  fireEvent.click(screen.getByRole("tab", { name: "Terminal" }));
  await settle();
  expect(calls("open_in_terminal")).toEqual([["open_in_terminal", { id: 12 }]]);
  expect(onTerminal).toHaveBeenCalledWith("%9");
  vi.mocked(invoke).mockReset();
});

test("the phone's drop-down runs the same handler as the tab", async () => {
  const { onTranscript } = view({ terminal: true });
  const menu = screen.getByRole("combobox", { name: "Agent view" }) as HTMLSelectElement;
  expect(menu.value).toBe("terminal");
  fireEvent.change(menu, { target: { value: "transcript" } });
  expect(calls("back_to_json")).toEqual([["back_to_json", { id: 12 }]]);
  await settle();
  expect(onTranscript).toHaveBeenCalledTimes(1);
});

test("a message that cannot be sent stays in the box, with the reason", async () => {
  vi.mocked(invoke).mockImplementation(async (cmd: string) => {
    if (cmd === "transcript_log") return EMPTY_LOG;
    if (cmd === "pane_prompting") throw "The agent's pane is gone.";
  });
  view();
  await settle();
  const box = screen.getByRole("textbox", { name: "Message to Fix it" }) as HTMLTextAreaElement;
  fireEvent.change(box, { target: { value: "Run the tests" } });
  fireEvent.click(screen.getByRole("button", { name: "Send" }));
  await settle();
  expect(screen.getByText("Not sent: The agent's pane is gone. Your text is kept.")).toBeTruthy();
  expect(box.value).toBe("Run the tests");
  expect(calls("send_to_pane")).toEqual([]);
  vi.mocked(invoke).mockReset();
  fireEvent.change(box, { target: { value: "" } });
});

test("the Timestamps switch keeps its setting for the next agent opened", async () => {
  view();
  const timestamps = () => screen.getByRole("switch", { name: "Timestamps" }) as HTMLInputElement;
  const before = timestamps().checked;
  fireEvent.click(timestamps());
  cleanup();
  view();
  expect(timestamps().checked).toBe(!before);
  fireEvent.click(timestamps());
});

test("the context bar is as wide as the share of the context window used", () => {
  view({ tokens: 50_000, contextWindow: 200_000 });
  const meter = screen.getByRole("meter", { name: "Context used" });
  expect(meter.getAttribute("aria-valuenow")).toBe("25");
  expect((meter.firstElementChild as HTMLElement).style.width).toBe("25%");
});

test("no context bar while the window's size is not known", () => {
  view({ contextWindow: null });
  expect(screen.queryByRole("meter")).toBeNull();
});

test("a dialog moves when dragged by its heading or a part marked for it, and goes back to the middle on closing", () => {
  document.addEventListener("pointerdown", dragDialog);
  try {
    render(
      <dialog open>
        <h2>New item</h2>
        <div data-drags-dialog>Limits</div>
        <button>Add</button>
      </dialog>,
    );
    const d = document.querySelector("dialog")!;
    // jsdom lays nothing out: a 400×300 dialog in the 1024×768 window.
    d.getBoundingClientRect = () => ({ left: 200, top: 100, right: 600, bottom: 400, width: 400, height: 300, x: 200, y: 100, toJSON() {} });
    const press = (el: Element, x: number, y: number) => el.dispatchEvent(new MouseEvent("pointerdown", { bubbles: true, button: 0, clientX: x, clientY: y }));
    const move = (x: number, y: number) => window.dispatchEvent(new MouseEvent("pointermove", { clientX: x, clientY: y }));
    press(screen.getByRole("heading"), 100, 100);
    move(130, 90);
    window.dispatchEvent(new MouseEvent("pointerup"));
    expect(d.style.translate).toBe("30px -10px");
    // A press on a button inside does not drag.
    press(screen.getByRole("button"), 100, 100);
    move(200, 200);
    window.dispatchEvent(new MouseEvent("pointerup"));
    expect(d.style.translate).toBe("30px -10px");
    press(screen.getByText("Limits"), 100, 100);
    move(110, 111);
    window.dispatchEvent(new MouseEvent("pointerup"));
    expect(d.style.translate).toBe("40px 1px");
    d.dispatchEvent(new Event("close"));
    expect(d.style.translate).toBe("");
  } finally {
    document.removeEventListener("pointerdown", dragDialog);
  }
});

// The account the session runs on decides whether it takes images: DeepSeek's model can't read them.
const runsOn = (kind: string) =>
  vi.mocked(invoke).mockImplementation(async (cmd: string) => (cmd === "agent_account_kind" ? kind : cmd === "transcript_log" ? EMPTY_LOG : undefined));

test("on a DeepSeek account the image button is off with the reason, and a pasted image is not added", async () => {
  runsOn("deepseek");
  view();
  await settle();
  expect(calls("agent_account_kind")).toEqual([["agent_account_kind", { pane: "%7" }]]);
  const button = screen.getByRole("button", { name: "Add image" }) as HTMLButtonElement;
  expect(button.disabled).toBe(true);
  expect(button.title).toBe("This conversation runs on DeepSeek, whose model can't read images.");
  const image = new File([new Uint8Array([1])], "p.png", { type: "image/png" });
  const box = screen.getByRole("textbox", { name: "Message to Fix it" });
  fireEvent.paste(box, { clipboardData: { files: [image] } });
  expect(fireEvent.dragOver(box)).toBe(false); // over the box, a drop is allowed, so the box gets it and not the page
  fireEvent.drop(box, { dataTransfer: { files: [image] } });
  await settle();
  expect(screen.getByText("This conversation runs on DeepSeek, whose model can't read images.", { selector: ":not(button)" })).toBeTruthy();
  expect(calls("save_attachment")).toEqual([]);
});

test("on a Claude account the image button is on", async () => {
  runsOn("claude");
  view();
  await settle();
  const button = screen.getByRole("button", { name: "Add image" }) as HTMLButtonElement;
  expect(button.disabled).toBe(false);
  expect(button.title).toBe("Add image");
});

test("the account is checked again every minute, and a failed check leaves images on", async () => {
  vi.useFakeTimers();
  try {
    let kind: Promise<string> = Promise.reject(new Error("gone"));
    vi.mocked(invoke).mockImplementation(async (cmd: string) => (cmd === "agent_account_kind" ? kind : cmd === "transcript_log" ? EMPTY_LOG : undefined));
    view();
    await settle();
    expect((screen.getByRole("button", { name: "Add image" }) as HTMLButtonElement).disabled).toBe(false);
    kind = Promise.resolve("deepseek");
    await act(async () => void vi.advanceTimersByTime(60_000));
    expect(calls("agent_account_kind")).toHaveLength(2);
    expect((screen.getByRole("button", { name: "Add image" }) as HTMLButtonElement).disabled).toBe(true);
  } finally {
    vi.useRealTimers();
  }
});

test("an agent with no pane is not asked for its account", async () => {
  runsOn("deepseek");
  view({ pane: "" });
  await settle();
  expect(calls("agent_account_kind")).toEqual([]);
});

test("an answer that comes after the page has closed is dropped", async () => {
  let answer: (kind: string) => void = () => {};
  vi.mocked(invoke).mockImplementation((cmd: string) =>
    cmd === "agent_account_kind" ? new Promise((r) => (answer = r)) : Promise.resolve(cmd === "transcript_log" ? EMPTY_LOG : undefined),
  );
  const { unmount } = render(
    <LogView sessionId="s1" transcript="s1" agent={{ name: "Fix it", working: false, pane: "%7", persona: "dev", model: "claude-opus-4", tokens: 1, contextWindow: 2 }} conversation={false} onTerminal={vi.fn()} handoff={{ id: 12, kind: "terminal", folder: "/tmp/f" }} terminal={false} onTranscript={vi.fn()} itemId={12} />,
  );
  unmount();
  await act(async () => answer("deepseek"));
  expect(calls("agent_account_kind")).toHaveLength(1);
});
