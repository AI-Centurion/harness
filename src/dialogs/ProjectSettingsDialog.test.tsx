import { render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { ProjectSettingsDialog } from "../dialogs";
import { makeProject } from "../mock/fixtures";
import { backend } from "./dialogs.helpers";

// The settings dialog for a project with two folders, its settings and accounts loaded.
async function settingsDialog(busy: boolean) {
  backend({ get_project_settings: () => ({ instructions: "" }), list_claude_accounts: () => [{ name: "work", kind: "claude" }, { name: "ds", kind: "deepseek" }] });
  const project = makeProject("p1", "Alpha", { project_contexts: [{ path: "/a", tmux_session: null }, { path: "/b", tmux_session: null }] });
  render(<ProjectSettingsDialog project={project} busy={busy} onAccount={vi.fn()} onPrVisibility={vi.fn()} onDependabotPrs={vi.fn()} onClose={vi.fn()} />);
  await screen.findByRole("option", { name: "work" });
  return [screen.getByRole("combobox", { name: /^Account/ }), screen.getByRole("checkbox", { name: /Show Dependabot/ }), screen.getByRole("combobox", { name: /^a/ }), screen.getByRole("combobox", { name: /^b/ })] as HTMLInputElement[];
}

test("project settings: a DeepSeek account is offered marked DeepSeek", async () => {
  await settingsDialog(false);
  expect(screen.getByRole("option", { name: "ds (DeepSeek)" })).toBeTruthy();
});

test("project settings: the account and Dependabot controls are enabled once loaded", async () => {
  expect((await settingsDialog(false)).map((c) => c.disabled)).toEqual([false, false, false, false]);
});

test("project settings: while an account or Dependabot change saves, their controls are disabled", async () => {
  expect((await settingsDialog(true)).map((c) => c.disabled)).toEqual([true, true, true, true]);
});
