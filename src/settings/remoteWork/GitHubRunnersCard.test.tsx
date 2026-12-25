// Settings → Remote work → GitHub runners: setting up the GitHub App, by button or by hand, removing it, and choosing
// the Claude account whose token runners use.
import { invoke } from "@tauri-apps/api/core";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { ACCOUNTS } from "../../mock/fixtures";
import { GitHubRunnersCard } from "./GitHubRunnersCard";

const REPOSITORIES = [
  { project_id: "p1", project_name: "App", name: "acme/app", folder: "/w/app" },
  { project_id: "p2", project_name: "Site", name: "acme/site", folder: "/w/site" },
];

type Answers = Record<string, (a: Record<string, unknown>) => unknown>;

function show(over: Answers = {}) {
  const answers: Answers = {
    github_app_id: () => null,
    project_repositories: () => REPOSITORIES,
    create_github_app: () => "42",
    github_runner_account: () => "@auto",
    list_claude_accounts: () => ACCOUNTS,
    main_claude_token_saved: () => false,
    repositories_with_own_claude_token: () => [],
    ...over,
  };
  vi.mocked(invoke).mockImplementation(async (cmd, a) => answers[cmd]?.(a as Record<string, unknown>));
  return render(<GitHubRunnersCard relaySetUp />);
}
const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);
const press = async (name: string) => fireEvent.click(await screen.findByRole("button", { name }));
const token = () => screen.getByRole<HTMLSelectElement>("combobox", { name: "Claude token" });

test("sets up the App for the chosen repository, and the card then says Ready", async () => {
  show();
  expect(await screen.findByText("Not set up")).toBeTruthy();
  fireEvent.change(await screen.findByLabelText("Repository"), { target: { value: "1" } });
  await press("Set up GitHub");
  expect(await screen.findByText("42")).toBeTruthy();
  expect(await screen.findByText("Ready")).toBeTruthy();
  expect(calls("create_github_app")).toEqual([{ folder: "/w/site" }]);
});

test("Cancel ends the wait, and the reason shows", async () => {
  let cancelled: (reason: string) => void = () => {};
  show({
    create_github_app: () => new Promise((_, reject) => (cancelled = reject)),
    cancel_github_app_creation: () => cancelled("GitHub setup was cancelled."),
  });
  await screen.findByLabelText("Repository");
  await press("Set up GitHub");
  await press("Cancel");
  expect(await screen.findByText("GitHub setup was cancelled.")).toBeTruthy();
  expect(await screen.findByRole("button", { name: "Set up GitHub" })).toBeTruthy();
});

test("with no repository, says so and cannot set up", async () => {
  show({ project_repositories: () => [] });
  expect(await screen.findByText("None of your projects has a repository on GitHub yet")).toBeTruthy();
  expect(screen.getByRole<HTMLButtonElement>("button", { name: "Set up GitHub" }).disabled).toBe(true);
});

test("saves an existing App's id and the text of its key file, then removes it after asking", async () => {
  show();
  await press("Use existing");
  const save = screen.getByRole<HTMLButtonElement>("button", { name: "Save" });
  fireEvent.change(screen.getByLabelText("App ID"), { target: { value: " 123456 " } });
  expect(save.disabled).toBe(true);
  const file = Object.assign(new File([], "app.pem"), { text: async () => "PEM" });
  fireEvent.change(screen.getByLabelText("Private key (.pem)"), { target: { files: [file] } });
  fireEvent.click(save);
  await press("Remove the GitHub App");
  expect(calls("remove_github_app")).toEqual([]);
  await press("Remove");
  expect(await screen.findByRole("button", { name: "Use existing" })).toBeTruthy();
  expect(calls("save_github_app")).toEqual([{ appId: "123456", privateKey: "PEM" }]);
  expect(calls("remove_github_app")).toHaveLength(1);
});

test("the Claude token is Automatic or an account that has one", async () => {
  show();
  await waitFor(() => expect(token().disabled).toBe(false));
  expect([...token().options].map((o) => o.text)).toEqual(["Automatic", "Main login", "work"]);
  fireEvent.change(token(), { target: { value: "work" } });
  expect(token().value).toBe("work");
  expect(calls("set_github_runner_account")).toEqual([{ account: "work" }]);
});

test("a choice the back end refuses goes back to the one before, with the error shown", async () => {
  show({ set_github_runner_account: () => Promise.reject("database is locked") });
  await waitFor(() => expect(token().disabled).toBe(false));
  fireEvent.change(token(), { target: { value: "work" } });
  expect(await screen.findByText("database is locked")).toBeTruthy();
  expect(token().value).toBe("@auto");
});

test("an App with no token to run on says so", async () => {
  show({ github_app_id: () => "42", github_runner_account: () => "@main" });
  expect(await screen.findByText("Needs a Claude token")).toBeTruthy();
});

test("a repository with a token of its own keeps it until Harness may replace it", async () => {
  show({ repositories_with_own_claude_token: () => ["acme/app"] });
  await press("Let Harness replace the Claude token of acme/app");
  await waitFor(() => expect(screen.queryByText("Uses its own Claude token")).toBeNull());
  expect(calls("replace_repository_claude_token")).toEqual([{ repository: "acme/app" }]);
});

test("a Keychain that does not answer shows why, and no state for the main login's token", async () => {
  show({ main_claude_token_saved: () => Promise.reject("The Keychain did not answer.") });
  expect(await screen.findByText("The Keychain did not answer.")).toBeTruthy();
  expect(screen.queryByText("None")).toBeNull();
});
