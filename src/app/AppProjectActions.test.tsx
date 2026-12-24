import { beforeEach, describe, expect, test, vi } from "vitest";
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import App from "../App";
import { project, Backend, serve, select, rowOf } from "./App.helpers";

// Unarchive, Production quality, Automatic account switching and the project settings dialog's account, pull request and Dependabot
// changes: each shows at once, disables the project's controls while its command runs, gives way to the next list
// load, and an error puts the project back with its message.
describe("project actions", () => {
  const ACTIONS = ["unarchive_project", "set_project_production", "set_project_automatic", "set_project_account", "set_project_pr_visibility", "set_project_dependabot_prs"];
  // A promise the test settles by hand, for what shows while a command is still running.
  function later() {
    let resolve!: (v: unknown) => void;
    let reject!: (e: unknown) => void;
    const promise = new Promise((res, rej) => ((resolve = res), (reject = rej)));
    return { promise, resolve, reject };
  }
  // The running call of each project command, by name.
  let pending: Record<string, ReturnType<typeof later>> = {};
  // Serves `b`, with each project command left running until the test settles it, and the settings dialog's commands.
  function serveActions(b: Backend) {
    serve(b);
    const base = vi.mocked(invoke).getMockImplementation()!;
    pending = {};
    vi.mocked(invoke).mockImplementation(async (cmd, args) => {
      if (ACTIONS.includes(cmd)) return (pending[cmd] = later()).promise;
      if (cmd === "get_project_settings") return { instructions: "" };
      if (cmd === "list_claude_accounts") return [{ name: "work", kind: "claude" }];
      if (cmd === "save_project_settings") return null;
      return base(cmd, args);
    });
    return b;
  }
  const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);
  const lists = () => calls("list_projects").length;
  // Settles `cmd`'s call, and waits for the list load it starts.
  async function settleCall(cmd: string, how: (p: ReturnType<typeof later>) => void) {
    const before = lists();
    await act(async () => how(pending[cmd]));
    await waitFor(() => expect(lists()).toBeGreaterThan(before));
    await act(async () => {});
  }
  const rowLi = (name: string) => rowOf(name).closest("li")!;
  const qualitySwitch = () => screen.getByRole("switch", { name: "Production quality" });
  const automatic = () => screen.getByRole("menuitemcheckbox", { name: "Automatic account switching" });
  const openActions = (name: string) => fireEvent.click(screen.getByRole("button", { name: `Actions for ${name}` }));

  beforeEach(() => {
    // jsdom has no modal dialogs; close fires `close` as a browser does.
    HTMLDialogElement.prototype.showModal = function () {
      this.open = true;
    };
    HTMLDialogElement.prototype.close = function () {
      this.open = false;
      this.dispatchEvent(new Event("close"));
    };
  });

  test("Settings (shortcut first) and Pair phone share one row below Archived's own row", async () => {
    serveActions({ projects: [project("p1", "Alpha")], more: { remote_access: () => ({ relayOrigin: "https://harness-relay.x.workers.dev" }) } });
    render(<App />);
    await screen.findByRole("button", { name: "Pair phone" });
    const actions = document.querySelector(".sidebar-actions") as HTMLElement;
    expect(Array.from(actions.querySelectorAll("button")).map((b) => b.textContent?.trim())).toEqual([`${actions.querySelector("kbd")?.textContent} Settings`, "Pair phone"]);
    expect(screen.getByRole("button", { name: "Archived" }).closest(".archived")?.contains(actions)).toBe(false);
  });

  test("Pair phone shows only once the relay is set up, without a restart", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    let relayOrigin: string | null = null;
    serveActions({ projects: [project("p1", "Alpha")], more: { remote_access: () => ({ relayOrigin }) } });
    render(<App />);
    await screen.findAllByText("Alpha");
    expect(calls("remote_access").length).toBeGreaterThan(0);
    expect(screen.queryByRole("button", { name: "Pair phone" })).toBeNull();
    relayOrigin = "https://harness-relay.x.workers.dev";
    await act(async () => void (await vi.advanceTimersByTimeAsync(5000)));
    expect(screen.getByRole("button", { name: "Pair phone" })).toBeTruthy();
    const asked = calls("remote_access").length;
    await act(async () => void (await vi.advanceTimersByTimeAsync(10000)));
    expect(calls("remote_access").length).toBe(asked);
    vi.useRealTimers();
  });

  test("Unarchive moves the project to the list at once, busy until its command ends, and the next load keeps it there", async () => {
    const b = serveActions({ projects: [project("p1", "Alpha"), project("p2", "Beta", { archived: true })] });
    render(<App />);
    await screen.findAllByText("Alpha");
    fireEvent.click(screen.getByRole("button", { name: "Archived" }));
    fireEvent.click(screen.getByRole("button", { name: "Unarchive Beta" }));
    expect(calls("unarchive_project")).toEqual([{ id: "p2" }]);
    expect(rowLi("Beta").getAttribute("aria-busy")).toBe("true");
    expect(screen.queryByRole("button", { name: "Unarchive Beta" })).toBeNull();
    b.projects = [project("p1", "Alpha"), project("p2", "Beta")];
    await settleCall("unarchive_project", (p) => p.resolve(null));
    expect(rowLi("Beta").hasAttribute("aria-busy")).toBe(false);
    expect(screen.queryByRole("button", { name: "Unarchive Beta" })).toBeNull();
  });

  test("a refused Unarchive puts the project back under Archived with its message; a later one clears it", async () => {
    const b = serveActions({ projects: [project("p1", "Alpha"), project("p2", "Beta", { archived: true })] });
    render(<App />);
    await screen.findAllByText("Alpha");
    fireEvent.click(screen.getByRole("button", { name: "Archived" }));
    fireEvent.click(screen.getByRole("button", { name: "Unarchive Beta" }));
    await settleCall("unarchive_project", (p) => p.reject("No such project"));
    const button = screen.getByRole("button", { name: "Unarchive Beta" }) as HTMLButtonElement;
    expect(button.disabled).toBe(false);
    expect(screen.getByText("No such project").id).toBe("unarchive-p2-error");
    expect(button.getAttribute("aria-describedby")).toBe("unarchive-p2-error");
    fireEvent.click(button);
    b.projects = [project("p1", "Alpha"), project("p2", "Beta")];
    await settleCall("unarchive_project", (p) => p.resolve(null));
    expect(screen.queryByText("No such project")).toBeNull();
  });

  test("Production quality flips at once and ignores clicks while it saves; the next load shows the saved value", async () => {
    const b = serveActions({ projects: [project("p1", "Alpha")] });
    select("p1");
    render(<App />);
    await screen.findAllByText("Alpha");
    fireEvent.click(qualitySwitch());
    expect(qualitySwitch().getAttribute("aria-checked")).toBe("true");
    expect(qualitySwitch().getAttribute("aria-disabled")).toBe("true");
    expect(rowLi("Alpha").getAttribute("aria-busy")).toBe("true");
    fireEvent.click(qualitySwitch());
    expect(calls("set_project_production")).toEqual([{ id: "p1", production: true }]);
    b.projects = [project("p1", "Alpha", { production: true })];
    await settleCall("set_project_production", (p) => p.resolve(null));
    expect(qualitySwitch().getAttribute("aria-checked")).toBe("true");
    expect(qualitySwitch().hasAttribute("aria-disabled")).toBe(false);
    // The load replaces the change: a list that says otherwise wins.
    fireEvent.click(qualitySwitch());
    expect(qualitySwitch().getAttribute("aria-checked")).toBe("false");
    await settleCall("set_project_production", (p) => p.resolve(null));
    expect(qualitySwitch().getAttribute("aria-checked")).toBe("true");
  });

  test("a refused Production quality change puts the switch back and shows the message until a later change saves", async () => {
    serveActions({ projects: [project("p1", "Alpha")] });
    select("p1");
    render(<App />);
    await screen.findAllByText("Alpha");
    fireEvent.click(qualitySwitch());
    await settleCall("set_project_production", (p) => p.reject("Database locked"));
    expect(qualitySwitch().getAttribute("aria-checked")).toBe("false");
    expect(screen.getByText("Database locked")).toBeTruthy();
    fireEvent.click(qualitySwitch());
    await settleCall("set_project_production", (p) => p.resolve(null));
    expect(screen.queryByText("Database locked")).toBeNull();
  });

  test("the phone menu's Production quality flips at once and ignores clicks while it saves", async () => {
    serveActions({ projects: [project("p1", "Alpha")] });
    select("p1");
    render(<App />);
    await screen.findAllByText("Alpha");
    fireEvent.click(screen.getByRole("button", { name: "More" }));
    const item = () => screen.getByRole("menuitemcheckbox", { name: "Production quality" });
    fireEvent.click(item());
    expect(item().getAttribute("aria-checked")).toBe("true");
    expect(item().getAttribute("aria-disabled")).toBe("true");
    fireEvent.click(item());
    expect(calls("set_project_production")).toHaveLength(1);
    await settleCall("set_project_production", (p) => p.resolve(null));
    expect(item().hasAttribute("aria-disabled")).toBe(false);
  });

  test("Automatic account switching flips at once, disables the project's menu while it saves, and a refusal puts it back", async () => {
    serveActions({ projects: [project("p1", "Alpha")] });
    render(<App />);
    await screen.findAllByText("Alpha");
    openActions("Alpha");
    fireEvent.click(automatic());
    expect(calls("set_project_automatic")).toEqual([{ id: "p1", on: true }]);
    expect(automatic().getAttribute("aria-checked")).toBe("true");
    expect(automatic().getAttribute("aria-disabled")).toBe("true");
    expect(screen.getAllByRole("menuitem").every((m) => m.getAttribute("aria-disabled") === "true")).toBe(true);
    expect(rowLi("Alpha").getAttribute("aria-busy")).toBe("true");
    await settleCall("set_project_automatic", (p) => p.reject("No account"));
    expect(automatic().getAttribute("aria-checked")).toBe("false");
    expect(automatic().hasAttribute("aria-disabled")).toBe(false);
    expect(screen.getByText("No account")).toBeTruthy();
  });

  // Opens Alpha's settings dialog and waits for its accounts.
  async function openSettings() {
    openActions("Alpha");
    fireEvent.click(screen.getByRole("menuitem", { name: "Project settings…" }));
    await waitFor(() => expect(screen.getAllByRole("option", { hidden: true, name: "work" })).toHaveLength(2));
  }
  const accountPicker = () => screen.getByRole("combobox", { hidden: true, name: "On this Mac" }) as HTMLSelectElement;
  const dependabot = () => screen.getByRole("switch", { hidden: true, name: "Dependabot pull requests" }) as HTMLInputElement;
  const accountTag = () => rowOf("Alpha").querySelector(".account-tag")?.textContent ?? null;

  test("a new account shows on the project at once, with the picker disabled until it saves, and the dialog stays open", async () => {
    serveActions({ projects: [project("p1", "Alpha")] });
    select("p1");
    render(<App />);
    await screen.findAllByText("Alpha");
    await openSettings();
    fireEvent.change(accountPicker(), { target: { value: "work" } });
    await waitFor(() => expect(calls("set_project_account")).toEqual([{ id: "p1", account: "work" }]));
    expect(accountTag()).toBe("work");
    expect(accountPicker().disabled).toBe(true);
    expect(dependabot().disabled).toBe(true);
    await settleCall("set_project_account", (p) => p.resolve(null));
    expect(accountPicker().disabled).toBe(false);
  });

  test("a refused account change puts the project back and shows the message in the dialog", async () => {
    serveActions({ projects: [project("p1", "Alpha", { account: "work" })] });
    render(<App />);
    await screen.findAllByText("Alpha");
    expect(accountTag()).toBe("work");
    await openSettings();
    fireEvent.change(accountPicker(), { target: { value: "" } });
    await waitFor(() => expect(calls("set_project_account")).toHaveLength(1));
    expect(accountTag()).toBeNull();
    await settleCall("set_project_account", (p) => p.reject("There is no saved account named x."));
    expect(screen.getByText("There is no saved account named x.")).toBeTruthy();
    expect(accountTag()).toBe("work");
    expect(accountPicker().disabled).toBe(false);
  });

  test("the account under a project's name names its provider in the tooltip", async () => {
    serveActions({ projects: [project("p1", "Alpha", { account: "ds", account_kind: "deepseek" }), project("p2", "Beta", { account: "work" })] });
    render(<App />);
    await screen.findAllByText("Alpha");
    expect(rowOf("Alpha").querySelector(".account-tag")?.getAttribute("title")).toBe("On the DeepSeek account ds");
    expect(rowOf("Beta").querySelector(".account-tag")?.getAttribute("title")).toBe("On the Claude account work");
  });

  test("choosing Automatic in the dialog turns the menu's switch on at once", async () => {
    serveActions({ projects: [project("p1", "Alpha", { account: "work" })] });
    render(<App />);
    await screen.findAllByText("Alpha");
    await openSettings();
    fireEvent.change(accountPicker(), { target: { value: "@auto" } });
    await waitFor(() => expect(calls("set_project_account")).toEqual([{ id: "p1", account: "@auto" }]));
    expect(accountTag()).toBeNull();
    openActions("Alpha");
    expect(automatic().getAttribute("aria-checked")).toBe("true");
  });

  test("a Dependabot change disables its switch until it saves; a refusal shows its message and puts the switch back", async () => {
    serveActions({ projects: [project("p1", "Alpha")] });
    render(<App />);
    await screen.findAllByText("Alpha");
    await openSettings();
    fireEvent.click(dependabot());
    await waitFor(() => expect(calls("set_project_dependabot_prs")).toEqual([{ id: "p1", on: true, overrides: {} }]));
    expect(dependabot().disabled).toBe(true);
    expect(dependabot().checked).toBe(true);
    await settleCall("set_project_dependabot_prs", (p) => p.reject("Database locked"));
    expect(screen.getByText("Database locked")).toBeTruthy();
    expect([dependabot().disabled, dependabot().checked]).toEqual([false, false]);
  });

  test("choosing None for a repository stores the choice", async () => {
    serveActions({ projects: [project("p1", "Alpha")] });
    render(<App />);
    await screen.findAllByText("Alpha");
    await openSettings();
    fireEvent.change(screen.getByRole("combobox", { hidden: true, name: "Pull requests shown from p1" }), { target: { value: "none" } });
    await waitFor(() => expect(calls("set_project_pr_visibility")).toEqual([{ id: "p1", visibility: { "/p1": "none" } }]));
  });

  test("while another change runs on the project, the dialog's controls are disabled", async () => {
    serveActions({ projects: [project("p1", "Alpha")] });
    render(<App />);
    await screen.findAllByText("Alpha");
    await openSettings();
    openActions("Alpha");
    fireEvent.click(automatic());
    expect([accountPicker().disabled, dependabot().disabled]).toEqual([true, true]);
  });
});
