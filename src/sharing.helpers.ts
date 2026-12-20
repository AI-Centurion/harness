// The fake back end and dialog stubs the sharing tests share: each test sets the commands' answers with `backend`.
import { screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { afterEach, beforeEach, vi } from "vitest";

type Handler = (args: any) => unknown;
export let handlers: Record<string, Handler> = {};
export function backend(over: Record<string, Handler> = {}) {
  handlers = over;
  vi.mocked(invoke).mockImplementation((async (cmd: string, args?: unknown) => handlers[cmd]?.(args)) as typeof invoke);
}
export const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);
export const fail = (message: string) => () => {
  throw message;
};
export const button = (name: string | RegExp) => screen.getByRole("button", { name }) as HTMLButtonElement;
export const dialog = () => document.querySelector("dialog") as HTMLDialogElement;

// Gives each test an empty back end and dialogs that open and close as in a browser.
export function stubDialogs() {
  beforeEach(() => {
    backend();
    HTMLDialogElement.prototype.showModal = function () {
      this.open = true;
    };
    HTMLDialogElement.prototype.close = function () {
      this.open = false;
      this.dispatchEvent(new Event("close"));
    };
  });
  afterEach(() => vi.useRealTimers());
}
