// The mock back end's Jira commands, as the browser mock (npm run mock) answers them.
import { expect, test } from "vitest";
import { type IssueFilters, NO_FILTERS } from "../jira/issueFilters";
import { DARK_MODE_ISSUE, JIRA_ACCOUNT, jiraAnswers } from "./jira";

const mine = { code: "WEB", others: false, filters: NO_FILTERS, limit: 50 };

test("busy-queue lists the user's issues without the ticket's, and Triage drops one", () => {
  const jira = jiraAnswers(true);
  expect(jira.jira_account()).toEqual(JIRA_ACCOUNT);
  expect(jira.jira_issues(mine)).toMatchObject({ issues: [{ key: "WEB-91" }, { key: "WEB-88" }], more: false });
  expect(jira.jira_issues({ ...mine, others: true })).toMatchObject({ issues: { length: 50 }, more: true });
  expect(jira.jira_issue({ url: DARK_MODE_ISSUE })).toMatchObject({ key: "WEB-12" });
  jira.triage_jira_issue({ url: jira.jira_issues(mine).issues[0].url });
  expect(jira.jira_issues(mine).issues.map((i) => i.key)).toEqual(["WEB-88"]);
});

test("a comment shows on its issue, and an unknown issue is refused", async () => {
  const jira = jiraAnswers(true);
  jira.comment_on_jira_issue({ url: DARK_MODE_ISSUE, body: "On it" });
  expect(jira.saved_jira_issue({ url: DARK_MODE_ISSUE })?.comments).toMatchObject([{ author: "Sam Lee", body: "On it" }]);
  expect(jira.saved_jira_issue({ url: "x" })).toBeNull();
  await expect(jira.jira_issue({ url: "x" })).rejects.toContain("no such issue");
});

test("Jira projects are searched, added to Harness and removed", () => {
  const jira = jiraAnswers(true);
  expect(jira.search_jira_projects({ search: "ops" })).toEqual([{ code: "OPS", name: "Operations" }]);
  jira.add_jira_project({ code: "OPS", name: "Operations", filters: NO_FILTERS });
  jira.remove_jira_project({ code: "WEB" });
  jira.remove_jira_project({ code: "MOB" });
  expect(jira.jira_projects({ project: "harness" })).toEqual([{ code: "OPS", name: "Operations", filters: NO_FILTERS }]);
  expect(jira.jira_projects({ project: "site" })).toEqual([]);
});

test("the epic, search term and label narrow the issues together", () => {
  const jira = jiraAnswers(true);
  const keys = (filters: Partial<IssueFilters>) => jira.jira_issues({ ...mine, filters: { ...NO_FILTERS, ...filters } }).issues.map((i) => i.key);
  expect(keys({ search_term: "DELIVERY" })).toEqual(["WEB-88"]);
  expect(keys({ epic_key: "WEB-90", label: "mobile" })).toEqual(["WEB-91"]);
  expect(keys({ epic_key: "WEB-90", label: "release" })).toEqual([]);
});

test("the other scenarios start not connected; connecting refuses a wrong token, and Disconnect signs out", () => {
  const jira = jiraAnswers(false);
  expect(jira.jira_account()).toBeNull();
  const signIn = { site: "acme.atlassian.net", email: "sam@acme.example" };
  expect(() => jira.connect_jira({ ...signIn, token: "wrong" })).toThrow("refused");
  expect(jira.connect_jira({ ...signIn, token: "right" })).toEqual(JIRA_ACCOUNT);
  jira.disconnect_jira();
  expect(jira.jira_account()).toBeNull();
});
