// The filters on a Jira project's listed issues: filling them in, changing them, and what the sidebar shows of them.
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, expect, test } from "vitest";
import { filtersText, NO_FILTERS } from "./issueFilters";
import { setJiraAccount } from "./jiraAccount";
import { JiraGroup } from "./JiraGroup";
import { calls, serveJira, settle, stubDialogs } from "./jira.helpers";

stubDialogs();
beforeEach(() => {
  localStorage.clear();
  setJiraAccount(null);
});

const MOB_FILTERS = { epic_key: "MOB-9", epic_title: "Fewer steps to sign in", search_term: "", label: "release", jql: "priority >= Medium" };
const click = (name: string | RegExp) => fireEvent.click(screen.getByRole("button", { name }));
const type = (field: string, value: string) => fireEvent.change(screen.getByLabelText(field), { target: { value } });
const issues = (code: string) => screen.queryAllByRole("button", { name: new RegExp(`^${code}-`) }).map((b) => b.textContent!.split(" ")[0]);

async function editFilters(name: string) {
  render(<JiraGroup project="harness" open rowKey="project" view={null} onView={() => {}} />);
  await screen.findByRole("button", { name: /^WEB-91/ });
  click(new RegExp(`^Filter the issues of ${name}`));
  await settle();
}

test("the filters in one line leave out the empty ones", () => {
  expect(filtersText(NO_FILTERS)).toBe("");
  expect(filtersText({ ...MOB_FILTERS, search_term: "log in" })).toBe("Epic: MOB-9 Fewer steps to sign in · Text: log in · Label: release · JQL: priority >= Medium");
});

test("a Jira project is added with the filters filled in, without the spaces around them", async () => {
  serveJira(true);
  render(<JiraGroup project="harness" open rowKey="project" view={null} onView={() => {}} />);
  await screen.findByRole("button", { name: /^WEB-91/ });
  click("Add a Jira project");
  fireEvent.click(await screen.findByRole("button", { name: "Payments (PAY)" }));
  await settle();
  type("Search term", " refund ");
  type("JQL query", "priority = High\n");
  click("Add");
  expect(await screen.findByTitle("Text: refund · JQL: priority = High")).toBeTruthy();
  expect(calls("add_jira_project")).toEqual([{ project: "harness", code: "PAY", name: "Payments", filters: { ...NO_FILTERS, search_term: "refund", jql: "priority = High" } }]);
  // The new row lists its issues after it appears.
  expect(await screen.findByText("No open issues assigned to you match the filters.")).toBeTruthy();
});

test("filters narrow the user's issues and the others', and clearing them lists all again", async () => {
  serveJira(true);
  await editFilters("Mobile apps");
  expect(issues("MOB")).toEqual(["MOB-31"]);
  type("Epic", "");
  type("Label", "");
  type("JQL query", "");
  click("Save");
  await waitFor(() => expect(issues("MOB")).toEqual(["MOB-31", "MOB-24"]));
  expect(calls("set_jira_project_filters")).toEqual([{ project: "harness", code: "MOB", filters: NO_FILTERS }]);
  expect(screen.queryByTitle(/^Epic: /)).toBeNull();
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("picking an epic lists its issues, from the first page of both lists", async () => {
  serveJira(true);
  await editFilters("Web");
  click("Cancel");
  fireEvent.click(screen.getAllByRole("button", { name: "Show all" })[0]);
  fireEvent.click(await screen.findByRole("button", { name: "Load more of the other issues in Web" }));
  await waitFor(() => expect(issues("WEB").length).toBeGreaterThan(60));
  click("Filter the issues of Web");
  await screen.findByRole("option", { name: "WEB-13 Help pages people can find" });
  type("Epic", "WEB-13");
  click("Save");
  await waitFor(() => expect(issues("WEB")).toEqual(["WEB-80", "WEB-79"]));
  const filters = { ...NO_FILTERS, epic_key: "WEB-13", epic_title: "Help pages people can find" };
  expect(calls("jira_issues").filter((args) => (args as { filters: typeof filters }).filters.epic_key === "WEB-13")).toEqual([
    { code: "WEB", others: false, filters, limit: 50 },
    { code: "WEB", others: true, filters, limit: 50 },
  ]);
});

test("a query Jira refuses shows Jira's error, keeps what was typed and saves nothing", async () => {
  serveJira(true);
  await editFilters("Web");
  type("JQL query", "(priority = High");
  click("Save");
  expect((await screen.findByRole("alert")).textContent).toContain("Expecting ')'");
  expect((screen.getByLabelText("JQL query") as HTMLTextAreaElement).value).toBe("(priority = High");
  type("JQL query", "priority = High ORDER BY rank");
  click("Save");
  await waitFor(() => expect(screen.getByRole("alert").textContent).toContain("ORDER BY"));
  click("Cancel");
  expect(screen.queryByTitle(/^JQL: /)).toBeNull();
});

test("the saved epic stays picked while the epics load, and when they cannot be loaded", async () => {
  let fail: (reason: string) => void = () => {};
  serveJira(true, { jira_epics: () => new Promise((_, reject) => (fail = reject)) });
  await editFilters("Mobile apps");
  const epic = screen.getByLabelText<HTMLSelectElement>("Epic");
  expect(within(epic).getByText("Loading…")).toBeTruthy();
  await act(async () => fail("Jira did not answer."));
  expect(screen.getByText("The epics could not be loaded. Jira did not answer.")).toBeTruthy();
  expect(epic.value).toBe("MOB-9");
  click("Save");
  await waitFor(() => expect(calls("set_jira_project_filters")).toEqual([{ project: "harness", code: "MOB", filters: MOB_FILTERS }]));
});
