// Settings → Remote connection → Tasks on GitHub: setting up the GitHub App, by button or by hand, removing it, and
// saving the Claude token to the repository.
import { invoke } from "@tauri-apps/api/core";
import { fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { GitHubAppSetting } from "./GitHubAppSetting";

const REPOSITORIES = [
  { project_id: "p1", project_name: "App", name: "acme/app", folder: "/w/app", claude_account: "work" },
  { project_id: "p2", project_name: "Site", name: "acme/site", folder: "/w/site", claude_account: null },
];

function answer(over: Record<string, (a: Record<string, unknown>) => unknown> = {}) {
  const answers: typeof over = {
    github_app_id: () => null,
    project_repositories: () => REPOSITORIES,
    create_github_app: () => "42",
    set_repository_claude_token: () => "saved",
    ...over,
  };
  vi.mocked(invoke).mockImplementation(async (cmd, a) => answers[cmd]?.(a as Record<string, unknown>));
}
const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);
const press = async (name: string) => fireEvent.click(await screen.findByRole("button", { name }));

async function setUp(repository = "acme/app") {
  render(<GitHubAppSetting />);
  fireEvent.change(await screen.findByLabelText("Repository"), { target: { value: String(REPOSITORIES.findIndex((r) => r.name === repository)) } });
  await press("Set up GitHub");
}

test("sets up the App for the chosen repository, then saves the token of its project's account there", async () => {
  answer();
  await setUp();
  expect(await screen.findByText("work")).toBeTruthy();
  expect((await screen.findByRole("status")).textContent).toContain("has the Claude token");
  expect(screen.getByText("42")).toBeTruthy();
  expect(calls("create_github_app")).toEqual([{ folder: "/w/app" }]);
  expect(calls("set_repository_claude_token")).toEqual([{ projectId: "p1", folder: "/w/app", token: null, replace: false }]);
});

test("the main login's token is offered under its name on the screen", async () => {
  answer({ project_repositories: () => [{ ...REPOSITORIES[0], claude_account: "@main" }] });
  await setUp();
  expect(await screen.findByText("Main login")).toBeTruthy();
  expect(calls("set_repository_claude_token")).toEqual([{ projectId: "p1", folder: "/w/app", token: null, replace: false }]);
});

test("asks before replacing a token that is already there", async () => {
  answer({ set_repository_claude_token: (a) => (a.replace ? "saved" : "already_there") });
  await setUp();
  await press("Keep it");
  expect(calls("set_repository_claude_token")).toHaveLength(1);
  await press("Save Claude token to GitHub");
  await press("Replace");
  await screen.findByRole("status");
  expect(calls("set_repository_claude_token").at(-1)).toEqual({ projectId: "p1", folder: "/w/app", token: null, replace: true });
});

test("asks for a token when the project's account has none, and shows why it was not saved", async () => {
  answer({ set_repository_claude_token: () => Promise.reject("gh: not signed in") });
  await setUp("acme/site");
  fireEvent.change(await screen.findByLabelText("Claude token"), { target: { value: " pasted " } });
  await press("Save Claude token to GitHub");
  expect(await screen.findByText("gh: not signed in")).toBeTruthy();
  expect(calls("set_repository_claude_token")).toEqual([{ projectId: "p2", folder: "/w/site", token: "pasted", replace: false }]);
});

test("Cancel ends the wait, and the reason shows under the button", async () => {
  let cancelled = (_: string) => {};
  answer({
    create_github_app: () => new Promise((_, reject) => (cancelled = reject)),
    cancel_github_app_creation: () => cancelled("GitHub setup was cancelled."),
  });
  await setUp();
  await press("Cancel");
  expect(await screen.findByText("GitHub setup was cancelled.")).toBeTruthy();
  expect(screen.getByRole("button", { name: "Set up GitHub" })).toBeTruthy();
});

test("with no repository, says so and cannot set up", async () => {
  answer({ project_repositories: () => [] });
  render(<GitHubAppSetting />);
  expect(await screen.findByText(/None of your projects/)).toBeTruthy();
  expect((await screen.findByRole<HTMLButtonElement>("button", { name: "Set up GitHub" })).disabled).toBe(true);
});

test("saves an existing App's id and the text of its key file, then removes it", async () => {
  answer();
  render(<GitHubAppSetting />);
  fireEvent.click(await screen.findByText("Enter an existing app"));
  const save = screen.getByRole<HTMLButtonElement>("button", { name: "Save" });
  fireEvent.change(screen.getByLabelText("App ID"), { target: { value: " 123456 " } });
  expect(save.disabled).toBe(true);
  const file = Object.assign(new File([], "app.pem"), { text: async () => "PEM" });
  fireEvent.change(screen.getByLabelText("Private key file (.pem)"), { target: { files: [file] } });
  fireEvent.click(save);
  await press("Remove");
  expect(await screen.findByText("Enter an existing app")).toBeTruthy();
  expect(calls("save_github_app")).toEqual([{ appId: "123456", privateKey: "PEM" }]);
  expect(calls("remove_github_app")).toHaveLength(1);
});
