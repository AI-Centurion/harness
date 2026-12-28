import { expect, test } from "vitest";
import { newProjectAnswers, newProjectPullRequests } from "./newProject";

type Answers = Record<string, (a?: Record<string, unknown>) => unknown>;

test("the mock lists the accounts, an account's repositories, and none for an unknown account", () => {
  const answers = newProjectAnswers(() => "/Users/me/workspace") as Answers;
  expect((answers.github_owners() as { login: string }[]).map((o) => o.login)).toEqual(["acme", "will-codes", "acme-labs", "oss-collective"]);
  expect((answers.owner_repos({ owner: "acme" }) as unknown[]).length).toBeGreaterThan(5);
  expect(answers.owner_repos({ owner: "nobody" })).toEqual([]);
});

test("a repository created in the mock comes first in its account, also in an account that had none", () => {
  const answers = newProjectAnswers(() => "/w") as Answers;
  expect(answers.create_github_repo({ owner: "acme", name: "fresh" })).toBe("acme/fresh");
  expect((answers.owner_repos({ owner: "acme" }) as { nameWithOwner: string; isPrivate: boolean }[])[0]).toMatchObject({ nameWithOwner: "acme/fresh", isPrivate: true });
  expect(answers.create_github_repo({ owner: "brand-new", name: "first" })).toBe("brand-new/first");
  expect((answers.owner_repos({ owner: "brand-new" }) as { nameWithOwner: string }[]).map((r) => r.nameWithOwner)).toEqual(["brand-new/first"]);
});

test("the mock's places start with the folders location; an added place comes once, and a new folder joins its place", () => {
  const answers = newProjectAnswers(() => "/Users/me/workspace") as Answers;
  type Place = { location: string; folders: { name: string; path: string }[]; error: null };
  const places = () => answers.folder_places() as Place[];
  expect(places().map((p) => p.location)).toEqual(["/Users/me/workspace"]);
  expect(places()[0].folders[0]).toEqual({ name: "harness", path: "/Users/me/workspace/harness" });
  answers.add_folder_place({ path: "/Users/me/Desktop" });
  answers.add_folder_place({ path: "/Users/me/Desktop" });
  answers.add_folder_place({ path: "/empty" });
  expect(places().map((p) => p.location)).toEqual(["/Users/me/workspace", "/Users/me/Desktop", "/empty"]);
  expect(places()[2].folders).toEqual([]);
  expect(answers.create_folder({ location: "/empty", name: "recipes" })).toBe("/empty/recipes");
  expect(places()[2].folders).toEqual([{ name: "recipes", path: "/empty/recipes" }]);
});

test("every folder the mock offers has two open pull requests, so the groups fill once one is added", () => {
  const prs = newProjectPullRequests();
  expect(Object.keys(prs)).toContain("/Users/me/workspace/widgets");
  expect(Object.values(prs).every((list) => list.length === 2)).toBe(true);
});

test("the mock's repositories say when they were updated and which are private, and a new one is updated now", () => {
  const answers = newProjectAnswers(() => "/w") as Answers;
  type Repo = { nameWithOwner: string; updatedAt: string; isPrivate: boolean };
  const acme = (name: string) => (answers.owner_repos({ owner: "acme" }) as Repo[]).find((r) => r.nameWithOwner === name);
  expect(acme("acme/widgets")).toEqual({ nameWithOwner: "acme/widgets", updatedAt: "2026-12-01T10:00:00.000Z", isPrivate: true });
  expect(acme("acme/harness")).toEqual({ nameWithOwner: "acme/harness", updatedAt: "2026-11-28T12:00:00.000Z", isPrivate: false });
  answers.create_github_repo({ owner: "acme", name: "brand-new" });
  expect(acme("acme/brand-new")?.updatedAt).toBe("2026-12-01T12:00:00.000Z");
});

test("a repository cloned into the folders location has pull requests 1, ready, and 2, not ready", () => {
  const prs = newProjectPullRequests()["/Users/me/workspace/design-system"];
  expect(prs.map((p) => [p.number, p.readyToMerge, p.url])).toEqual([
    [1, true, "https://github.com/acme/design-system/pull/1"],
    [2, false, "https://github.com/acme/design-system/pull/2"],
  ]);
});
