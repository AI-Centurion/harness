// A ticket's GitHub and Jira links open the issue in the main area.
import { expect, test } from "vitest";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import App from "../App";
import { OVERFLOW_ISSUE } from "../mock/issues";
import { DARK_MODE_ISSUE, jiraAnswers } from "../mock/jira";
import { item, project, serve, select, stored } from "./App.helpers";

test("a ticket's GitHub and Jira links open their issues, neither of which can be triaged again", async () => {
  const more = { ...(jiraAnswers(true) as Record<string, (args: any) => unknown>), ticket_issue: () => OVERFLOW_ISSUE };
  serve({ projects: [project("p1", "Alpha")], queue: [item(5, "p1", { state: "queued", issue_url: OVERFLOW_ISSUE.url, jira_url: DARK_MODE_ISSUE })], listed: true, more });
  select("p1");
  render(<App />);
  fireEvent.click(await screen.findByRole("button", { name: "GitHub" }));
  expect(await screen.findByRole("heading", { name: `#48 ${OVERFLOW_ISSUE.title}` })).toBeTruthy();
  await waitFor(() => expect(stored().view).toMatchObject({ ticketIssue: 5 }));
  fireEvent.click(within(document.querySelector<HTMLElement>(".queue-links")!).getByRole("button", { name: "Jira" }));
  expect(await screen.findByRole("heading", { name: "WEB-12 Offer a dark theme" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Triage" })).toBeNull();
});
