// The sidebar's Jira group: the issues it lists, and adding and removing Jira projects.
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import { MeContext, OWNER } from "../sharing";
import { NO_FILTERS } from "./issueFilters";
import { reloadJiraLists } from "./jira";
import { setJiraAccount } from "./jiraAccount";
import { JiraGroup } from "./JiraGroup";
import { calls, serveJira, settle, stubDialogs } from "./jira.helpers";

stubDialogs();
beforeEach(() => {
  localStorage.clear();
  setJiraAccount(null);
});

const group = (onView = vi.fn()) => <JiraGroup project="harness" open rowKey="project" view={null} onView={onView} />;
const issueRows = () => screen.queryAllByRole("button", { name: /^WEB-/ });
const WEB = { code: "WEB", name: "Web", filters: NO_FILTERS };
const onlyWeb = { jira_projects: () => [WEB] };
const click = (name: string | RegExp) => fireEvent.click(screen.getByRole("button", { name }));

test("nothing shows while Jira is not connected", async () => {
  serveJira(false);
  const { container } = render(group());
  await settle();
  expect(container.innerHTML).toBe("");
});

test("nothing shows, and Jira is not asked, for someone who may only read", async () => {
  serveJira(true);
  const { container } = render(<MeContext value={{ ...OWNER, access: "read" }}>{group()}</MeContext>);
  await settle();
  expect(container.innerHTML).toBe("");
  expect(calls("jira_account")).toEqual([]);
});

test("lists the user's issues; one opens in the main area", async () => {
  serveJira(true);
  const onView = vi.fn();
  render(group(onView));
  await screen.findByRole("button", { name: /^WEB-91/ });
  expect(issueRows()).toHaveLength(2);
  click(/^WEB-91/);
  expect(onView).toHaveBeenCalledWith({ session: "project", jiraIssue: "https://acme.atlassian.net/browse/WEB-91", label: "WEB-91 Checkout button overlaps the total on narrow screens" });
});

test("Show all adds the other issues a page at a time, and Show fewer takes them out", async () => {
  serveJira(true, onlyWeb);
  render(group());
  await screen.findByRole("button", { name: /^WEB-91/ });
  click("Show all");
  await waitFor(() => expect(issueRows()).toHaveLength(52));
  expect(issueRows()[0].textContent).toContain("WEB-91");
  click("Load more of the other issues in Web");
  // The first page stays while the longer list loads.
  expect(issueRows()).toHaveLength(52);
  await waitFor(() => expect(issueRows().length).toBeGreaterThan(60));
  expect(screen.queryByRole("button", { name: /^Load more/ })).toBeNull();
  click("Show fewer");
  expect(issueRows()).toHaveLength(2);
});

test("Load more asks for the next page of the user's own issues, and a failure keeps the first", async () => {
  const issue = { key: "WEB-1", title: "One", url: "u1" };
  serveJira(true, {
    ...onlyWeb,
    jira_issues: ({ limit }) => {
      if (limit === 100) throw "Jira did not answer.";
      return { issues: [issue], more: true };
    },
  });
  render(group());
  fireEvent.click(await screen.findByRole("button", { name: "Load more of your issues in Web" }));
  expect(await screen.findByText("Jira did not answer.")).toBeTruthy();
  expect(issueRows()).toHaveLength(1);
});

test("the lists are fetched again at once when a ticket takes or gives back an issue", async () => {
  serveJira(true, onlyWeb);
  render(group());
  await screen.findByRole("button", { name: /^WEB-91/ });
  const before = calls("jira_issues").length;
  act(() => reloadJiraLists());
  await waitFor(() => expect(calls("jira_issues")).toHaveLength(before + 1));
});

test("+ searches the Jira projects not added yet and adds the one picked; remove takes one out", async () => {
  serveJira(true);
  render(group());
  await screen.findByRole("button", { name: /^WEB-91/ });
  click("Add a Jira project");
  expect(await screen.findByRole("button", { name: "Operations (OPS)" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Web (WEB)" })).toBeNull();
  fireEvent.change(screen.getByRole("textbox", { name: "Search Jira projects" }), { target: { value: "ops" } });
  await waitFor(() => expect(screen.queryByRole("button", { name: /^Payments/ })).toBeNull());
  click("Operations (OPS)");
  // Enter adds it without any filter.
  expect(document.activeElement).toBe(screen.getByRole("button", { name: "Add" }));
  click("Add");
  expect(await screen.findByText("Operations")).toBeTruthy();
  expect(calls("add_jira_project")).toEqual([{ project: "harness", code: "OPS", name: "Operations", filters: NO_FILTERS }]);
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(await screen.findByText("No open issues assigned to you.")).toBeTruthy();
  click(/^Remove Web /);
  await waitFor(() => expect(issueRows()).toHaveLength(0));
  click(/^Remove Operations /);
  click(/^Remove Mobile apps /);
  expect(await screen.findByText("Add a Jira project with + to list its issues.")).toBeTruthy();
});

test("the dialog says when no Jira project matches and shows what failed", async () => {
  serveJira(true, {
    jira_projects: () => [],
    add_jira_project: () => {
      throw "Could not save it.";
    },
  });
  render(group());
  await settle();
  click("Add a Jira project");
  fireEvent.click(await screen.findByRole("button", { name: "Web (WEB)" }));
  click("Add");
  expect(await screen.findByText("Could not save it.")).toBeTruthy();
  click("Back");
  fireEvent.change(screen.getByRole("textbox", { name: "Search Jira projects" }), { target: { value: "zzz" } });
  expect(await screen.findByText("No other Jira project matches.")).toBeTruthy();
  click("Cancel");
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("a failure to list, search or remove Jira projects shows", async () => {
  const fail = () => {
    throw "Jira did not answer.";
  };
  serveJira(true, { remove_jira_project: fail, search_jira_projects: fail });
  render(group());
  await screen.findByRole("button", { name: /^WEB-91/ });
  click(/^Remove Web /);
  expect(await screen.findAllByText("Jira did not answer.")).toHaveLength(1);
  click("Add a Jira project");
  await waitFor(() => expect(screen.getAllByText("Jira did not answer.")).toHaveLength(2));
});
