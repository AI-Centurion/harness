import { fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, vi } from "vitest";
import { Updates } from "../about";
import { stubDialogElement } from "../test/dialogElement";
import { fail, later } from "../test/promises";
import { invoke, poll } from "../transport";

export { fail, later };

type Handler = (args: any) => unknown;

// Each command answers from `handlers`, for invoke and poll alike; a handler that throws rejects. Unlisted commands
// never answer.
let handlers: Record<string, Handler> = {};

export function backend(over: Record<string, Handler>) {
  handlers = over;
}

const answer = async (cmd: string, args?: unknown) => (cmd in handlers ? handlers[cmd](args) : new Promise(() => {}));

export const calls = (cmd: string) => [...vi.mocked(invoke).mock.calls, ...vi.mocked(poll).mock.calls].filter(([c]) => c === cmd);

let hidden = false;

export function setHidden(value: boolean) {
  hidden = value;
}

beforeEach(() => {
  handlers = {};
  hidden = false;
  Object.defineProperty(document, "hidden", { configurable: true, get: () => hidden });
  vi.mocked(invoke).mockImplementation(answer as typeof invoke);
  vi.mocked(poll).mockImplementation(answer as typeof poll);
  stubDialogElement();
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

export const button = (name: string | RegExp) => screen.getByRole("button", { name }) as HTMLButtonElement;

export const status = () => screen.getByRole("status");

export const popover = () => document.getElementById("whats-new") as HTMLElement;

export type Status = Record<string, unknown>;

export const report = (status: Status, version = "1.0.0") => ({ version, status });

export const AVAILABLE = { state: "available", version: "1.1.0", notes: [], failed: null, waiting: null };

export const NOTES = [
  { version: "1.1.0", items: [{ text: "feat: shiny button" }, { text: "fix(ui): crash on open" }, { text: "chore: bump deps" }, { text: "untagged change" }], published: "2026-12-01T00:00:00Z", latest: "1.1.2" },
  { version: "1.0.0", items: [{ text: "feat!: new start" }] },
];

// Renders the version line with update_status answering `status` and health answering `health`.
export async function versionLine(status: Status, health: Handler = () => []) {
  backend({ update_status: () => report(status), health, ...handlers });
  const view = render(<Updates />);
  await screen.findByRole("button", { name: "About Harness 1.0.0" });
  return view;
}

// ---------------------------------------------------------------------------------------------------------------------
// AboutDialog

export const about = () => document.querySelector("dialog.about") as HTMLDialogElement;

export async function openAbout(status: Status = { state: "up_to_date" }) {
  await versionLine(status);
  const opener = button("About Harness 1.0.0");
  opener.focus();
  fireEvent.click(opener);
  return opener;
}
