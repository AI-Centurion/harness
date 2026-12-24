// The mock back end's GitHub App commands, as the browser mock (npm run mock) answers them.
import { expect, test, vi } from "vitest";
import { ACCOUNTS, makeProject } from "./fixtures";
import { githubAppAnswers } from "./githubApp";

const app = () => githubAppAnswers(() => [makeProject("harness", "Harness"), makeProject("api", "API")], ACCOUNTS);

test("creates the App after a while, unless cancelled", async () => {
  vi.useFakeTimers();
  const answers = app();
  const created = answers.create_github_app({});
  vi.runAllTimers();
  expect(await created).toBe("123456");
  expect(answers.github_app_id({})).toBe("123456");
  const cancelled = answers.create_github_app({});
  answers.cancel_github_app_creation({});
  await expect(cancelled).rejects.toBe("GitHub setup was cancelled.");
  vi.useRealTimers();
});

test("only the first repository already has a Claude token", () => {
  const answers = app();
  expect(answers.project_repositories({})).toEqual([
    { project_id: "harness", project_name: "Harness", name: "acme/harness", folder: "/harness", claude_account: "work" },
    { project_id: "api", project_name: "API", name: "acme/api", folder: "/api", claude_account: "work" },
  ]);
  expect(answers.set_repository_claude_token({ folder: "/harness", replace: false })).toBe("already_there");
  expect(answers.set_repository_claude_token({ folder: "/harness", replace: true })).toBe("saved");
  expect(answers.set_repository_claude_token({ folder: "/api", replace: false })).toBe("saved");
});
