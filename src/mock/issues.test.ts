// The mock back end's GitHub issue commands, as the browser mock (npm run mock) answers them.
import { expect, test } from "vitest";
import { ISSUE_REPO, ISSUES, issueAnswers, OVERFLOW_ISSUE } from "./issues";

test("busy-queue's folder is on GitHub with two triage issues, and Triage and Won't fix drop one each", async () => {
  const gh = issueAnswers(true, "/h");
  expect(gh.folder_repos({ paths: ["/h", "/x"] })).toEqual([ISSUE_REPO, null]);
  expect(gh.list_issues().map((i) => i.number)).toEqual([57, 61]);
  expect(await gh.issue_detail({ number: 57 })).toBe(ISSUES[0]);
  await expect(gh.issue_detail({ number: 1 })).rejects.toBe("Could not find issue #1.");
  gh.triage_issue({ number: 57 });
  await expect(gh.wont_fix_issue({ number: 61, reason: " " })).rejects.toBe("Write why it won't be fixed.");
  gh.wont_fix_issue({ number: 61, reason: "dup" });
  expect(gh.list_issues()).toEqual([]);
});

test("a ticket's issue opens from its saved copy, and a completed ticket's error stays until dismissed", () => {
  const gh = issueAnswers(true, "/h");
  expect([gh.saved_issue({ number: 57 }), gh.saved_issue({ number: 1 })]).toEqual([ISSUES[0], null]);
  expect([gh.saved_ticket_issue(), gh.ticket_issue()]).toEqual([OVERFLOW_ISSUE, OVERFLOW_ISSUE]);
  expect(gh.issue_errors({ project: "site" })).toEqual([]);
  const [{ id }] = gh.issue_errors({ project: "harness" });
  gh.dismiss_issue_error({ id });
  expect(gh.issue_errors({ project: "harness" })).toEqual([]);
});

test("other scenarios have no GitHub folder and no issues", () => {
  const gh = issueAnswers(false, "/h");
  expect(gh.folder_repos({ paths: ["/h"] })).toEqual([null]);
  expect(gh.list_issues()).toEqual([]);
});
