// Shared by the Jira tests: the browser mock's Jira commands (src/mock/jira.ts) as the back end, some answered otherwise.
import { act } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { vi } from "vitest";
import { jiraAnswers } from "../mock/jira";

type Answers = Record<string, (args: Record<string, unknown>) => unknown>;

export function serveJira(connected: boolean, over: Answers = {}) {
  const answers = { ...(jiraAnswers(connected) as unknown as Answers), ...over };
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation((async (cmd: string, args: Record<string, unknown>) => answers[cmd]?.(args)) as typeof invoke);
}

export const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, args]) => args);
export const settle = () => act(async () => {});

export function stubDialogs() {
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
    this.dispatchEvent(new Event("close"));
  };
}
