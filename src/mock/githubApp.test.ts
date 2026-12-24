// The mock back end's GitHub App commands, as the browser mock (npm run mock) answers them.
import { expect, test, vi } from "vitest";
import { makeProject } from "./fixtures";
import { githubAppAnswers } from "./githubApp";

const app = () => githubAppAnswers(() => [makeProject("harness", "Harness"), makeProject("api", "API")]);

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

test("only the first repository has a Claude token of its own, until Harness may replace it", () => {
  const answers = app();
  expect(answers.project_repositories({})).toEqual([
    { project_id: "harness", project_name: "Harness", name: "acme/harness", folder: "/harness" },
    { project_id: "api", project_name: "API", name: "acme/api", folder: "/api" },
  ]);
  expect(answers.repositories_with_own_claude_token({})).toEqual(["acme/harness"]);
  answers.replace_repository_claude_token({ repository: "acme/harness" });
  expect(answers.repositories_with_own_claude_token({})).toEqual([]);
});

test("a project follows the app's account for GitHub runners until it chooses its own", () => {
  const answers = app();
  answers.set_github_runner_account({ account: "work" });
  expect(answers.get_project_settings({ id: "api" })).toEqual({ instructions: "", github_runner_account: "", app_github_runner_account: "work" });
  answers.set_project_github_runner_account({ id: "api", account: "@main" });
  expect(answers.get_project_settings({ id: "api" })).toMatchObject({ github_runner_account: "@main" });
  expect(answers.github_runner_account({})).toBe("work");
});
