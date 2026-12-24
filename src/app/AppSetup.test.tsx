// First-start setup in the Mac window: it ends only after its last step, the main login's token.
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, expect, test, vi } from "vitest";
import App from "../App";
import { serve } from "./App.helpers";

// jsdom has no ResizeObserver, which a terminal uses.
beforeEach(() => void vi.stubGlobal("ResizeObserver", class { observe() {} disconnect() {} }));

const ended = () => vi.mocked(invoke).mock.calls.filter(([cmd]) => cmd === "end_setup").length;

test("once everything is found, setup asks for a token, and skipping it ends setup", async () => {
  let found = false;
  const setup_check = () => ({ items: [{ name: "claude", found }], restart: false, backup: true });
  serve({ projects: [], more: { setup_check, main_claude_token_saved: () => false, end_setup: () => null } });
  render(<App />);
  await screen.findByText("Install Claude Code");
  found = true;
  fireEvent.click(await screen.findByRole("button", { name: "Skip" }, { timeout: 4000 }));
  expect(await screen.findByText(/Setup is finished/)).toBeTruthy();
  await waitFor(() => expect(ended()).toBe(1));
});

test("a Mac that is already set up goes straight in, without a token", async () => {
  const setup_check = vi.fn(() => ({ items: [{ name: "claude", found: true }], restart: false, backup: true }));
  serve({ projects: [], more: { setup_check, main_claude_token_saved: () => false } });
  render(<App />);
  expect(await screen.findByText("No project selected.")).toBeTruthy();
  await waitFor(() => expect(setup_check).toHaveBeenCalled());
  expect(document.querySelector(".setup")).toBeNull();
});
