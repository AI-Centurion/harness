import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { afterEach, expect, test, vi } from "vitest";
import { ProjectSettingsDialog } from "../dialogs";
import { makeProject } from "../mock/fixtures";
import { backend } from "./dialogs.helpers";

afterEach(() => vi.useRealTimers());

const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);
const choice = (name: string) => screen.getByRole<HTMLSelectElement>("combobox", { hidden: true, name });
const instructions = () => screen.getByRole<HTMLTextAreaElement>("textbox", { name: "Instructions" });

// The settings of a project with two folders, loaded. `answers` replace or add to the back end's.
async function settingsDialog({ busy = false, answers = {} }: { busy?: boolean; answers?: Parameters<typeof backend>[0] } = {}) {
  backend({
    get_project_settings: () => ({ instructions: "Mine.", github_runner_account: "", app_github_runner_account: "@auto" }),
    list_claude_accounts: () => [{ name: "work", kind: "claude" }, { name: "ds", kind: "deepseek" }],
    ...answers,
  });
  const project = makeProject("p1", "Alpha", { project_contexts: [{ path: "/a", tmux_session: null }, { path: "/b", tmux_session: null }] });
  const on = { account: vi.fn(async () => {}), prVisibility: vi.fn(async () => {}), dependabotPrs: vi.fn(async () => {}), close: vi.fn() };
  render(
    <ProjectSettingsDialog project={project} busy={busy} onAccount={on.account} onPrVisibility={on.prVisibility} onDependabotPrs={on.dependabotPrs} onClose={on.close} />,
  );
  await act(async () => {});
  return on;
}
const controls = () =>
  [choice("On this Mac"), screen.getByRole("switch", { hidden: true, name: "Dependabot pull requests" }), choice("Pull requests shown from a"), choice("Pull requests shown from b")] as HTMLInputElement[];

test("a DeepSeek account is offered on the Mac, marked DeepSeek, and not on GitHub runners", async () => {
  await settingsDialog();
  expect([...choice("On this Mac").options].map((o) => o.text)).toEqual(["Automatic", "Main login", "work", "ds (DeepSeek)"]);
  expect([...choice("On GitHub runners").options].map((o) => o.text)).toEqual(["App setting (Automatic)", "Automatic", "Main login", "work"]);
});

test("the account and pull request controls are enabled once loaded, and disabled while a change saves", async () => {
  await settingsDialog();
  expect(controls().map((c) => c.disabled)).toEqual([false, false, false, false]);
  document.body.innerHTML = "";
  await settingsDialog({ busy: true });
  expect(controls().map((c) => c.disabled)).toEqual([true, true, true, true]);
});

test("each repository's choices are stored as they are made", async () => {
  const on = await settingsDialog();
  fireEvent.change(choice("Pull requests shown from a"), { target: { value: "none" } });
  expect(on.prVisibility).toHaveBeenCalledWith({ "/a": "none" });
  fireEvent.change(choice("Dependabot pull requests from b"), { target: { value: "show" } });
  expect(on.dependabotPrs).toHaveBeenCalledWith(false, { "/b": true });
});

test("the account on GitHub runners is stored for this project; a refused choice goes back with the error", async () => {
  let refuse = false;
  await settingsDialog({ answers: { set_project_github_runner_account: () => (refuse ? Promise.reject("database is locked") : null) } });
  fireEvent.change(choice("On GitHub runners"), { target: { value: "work" } });
  await waitFor(() => expect(calls("set_project_github_runner_account")).toEqual([{ id: "p1", account: "work" }]));
  refuse = true;
  fireEvent.change(choice("On GitHub runners"), { target: { value: "@main" } });
  expect(await screen.findByText("database is locked")).toBeTruthy();
  expect(choice("On GitHub runners").value).toBe("work");
});

test("instructions are stored after a pause in the typing, and on Close", async () => {
  vi.useFakeTimers();
  const on = await settingsDialog({ answers: { save_project_settings: () => null } });
  fireEvent.change(instructions(), { target: { value: "Mine. A" } });
  fireEvent.change(instructions(), { target: { value: "Mine. All" } });
  expect(calls("save_project_settings")).toEqual([]);
  await act(async () => void vi.advanceTimersByTime(600));
  expect(calls("save_project_settings")).toEqual([{ id: "p1", instructions: "Mine. All" }]);
  fireEvent.change(instructions(), { target: { value: "Short." } });
  await act(async () => void fireEvent.click(screen.getByRole("button", { name: "Close" })));
  expect(calls("save_project_settings")).toHaveLength(2);
  expect(on.close).toHaveBeenCalledTimes(1);
});

test("instructions that could not be stored stay, and Close shows the error before it closes", async () => {
  const on = await settingsDialog({ answers: { save_project_settings: () => Promise.reject("disk full") } });
  const close = () => act(async () => void fireEvent.click(screen.getByRole("button", { name: "Close" })));
  fireEvent.change(instructions(), { target: { value: "Long text" } });
  await close();
  expect(screen.getByRole("alert").textContent).toBe("disk full");
  expect([instructions().value, on.close.mock.calls.length]).toEqual(["Long text", 0]);
  await close();
  expect(on.close).toHaveBeenCalledTimes(1);
});
