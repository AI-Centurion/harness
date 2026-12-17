// Every multi-line field outside the agent's message box takes dictation through DictatedTextarea (dictation.tsx):
// each shows the mic beside it, and what is said lands in it.
import { act, fireEvent, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { AskCard } from "./ask";
import { ProjectSettingsDialog } from "./dialogs";
import { RequestDialog } from "./diff";
import { makeItem, makeProject } from "./mock/fixtures";
import { BriefView, NewItemDialog } from "./queue";
import { dictateInto, installSpeech, lastSpeech } from "./test/speech";

let removeSpeech: () => void;
beforeEach(() => {
  localStorage.clear();
  removeSpeech = installSpeech();
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
    this.dispatchEvent(new Event("close"));
  };
});
afterEach(() => removeSpeech());

const settle = () => act(async () => {});
const box = (name: string | RegExp) => screen.getByRole("textbox", { hidden: true, name }) as HTMLTextAreaElement;

test("the New item box takes dictation, and adding stops it", async () => {
  let added!: (ok: boolean) => void;
  render(<NewItemDialog project="p1" name="Alpha" error={null} onAdd={() => new Promise((r) => (added = r))} onClose={() => {}} />);
  dictateInto(box("New item for Alpha"), "fix the login page");
  expect(box("New item for Alpha").value).toBe("fix the login page");
  const session = lastSpeech();
  fireEvent.click(screen.getByRole("button", { hidden: true, name: "Add" }));
  expect(session.aborted).toBe(true);
  await act(async () => added(true));
});

test("the brief's What should change box takes dictation", async () => {
  vi.mocked(invoke).mockImplementation((async (cmd: string) => (cmd === "queue_history" ? [] : undefined)) as typeof invoke);
  const chat = { error: null, onOpen: vi.fn(), onStart: vi.fn(async () => true) };
  render(<BriefView item={makeItem({ id: 9, state: "hold" })} error={null} personas={null} projects={[]} call={vi.fn(async () => true)} running={undefined} chat={chat} onDelete={vi.fn()} onArchive={vi.fn()} onMoved={vi.fn()} onPr={vi.fn()} />);
  await settle();
  dictateInto(box("What should change?"), "use the other file");
  expect(box("What should change?").value).toBe("use the other file");
});

test("the Request changes box takes dictation, and sending stops it", async () => {
  let sent!: () => void;
  render(<RequestDialog project="p1" draft="pr:5" label="What should change?" note="Goes to the agent." onSend={() => new Promise<void>((r) => (sent = r))} onSent={() => {}} onClose={() => {}} />);
  dictateInto(box("What should change?"), "rename the helper");
  expect(box("What should change?").value).toBe("rename the helper");
  const session = lastSpeech();
  fireEvent.click(screen.getByRole("button", { hidden: true, name: "Send" }));
  expect(session.aborted).toBe(true);
  await act(async () => sent());
});

test("a question's Other answer takes dictation", () => {
  const question = { question: "Which colour?", header: "Colour", options: [{ label: "Red", description: "" }], multiSelect: false };
  render(<AskCard asked={{ time: "2026-12-09T10:00:00Z", questions: [question] }} pane="%7" />);
  dictateInto(box("Other answer to: Which colour?"), "green");
  expect(box("Other answer to: Which colour?").value).toBe("green");
});

test("a project's instructions take dictation", async () => {
  vi.mocked(invoke).mockImplementation((async (cmd: string) => (cmd === "get_project_settings" ? { instructions: "Be brief." } : cmd === "list_claude_accounts" ? [] : undefined)) as typeof invoke);
  render(<ProjectSettingsDialog project={makeProject("p1", "Alpha")} busy={false} onAccount={vi.fn()} onPrVisibility={vi.fn()} onDependabotPrs={vi.fn()} onClose={vi.fn()} />);
  await settle();
  const instructions = box("Project-specific instructions");
  instructions.setSelectionRange(instructions.value.length, instructions.value.length);
  dictateInto(instructions, "Use tabs.");
  expect(box("Project-specific instructions").value).toBe("Be brief. Use tabs.");
});
