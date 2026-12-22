// The queue's notices of completed tickets whose issue could not be marked done.
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { expect, test, vi } from "vitest";
import { MeContext, OWNER } from "../sharing";
import { IssueErrors } from "./IssueErrors";

const jira = { id: 12, url: "https://acme.atlassian.net/browse/WEB-1", error: "Jira offers no done status." };
const github = { id: 13, url: "https://github.com/me/harness/issues/4", error: "GitHub did not answer." };
const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, args]) => args);

function serve() {
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation((async (cmd: string) => (cmd === "issue_errors" ? [jira, github] : null)) as typeof invoke);
}

test("each failure names its ticket and tracker, opens its issue, and goes when dismissed", async () => {
  serve();
  render(<IssueErrors project="p" />);
  expect(await screen.findByText("T12 is complete, but its Jira issue was not marked done: Jira offers no done status.")).toBeTruthy();
  expect(screen.getByText("T13 is complete, but its GitHub issue was not marked done: GitHub did not answer.")).toBeTruthy();
  fireEvent.click(screen.getAllByRole("button", { name: "Open issue" })[0]);
  expect(calls("open_url")).toEqual([{ url: jira.url }]);
  fireEvent.click(screen.getAllByRole("button", { name: "Dismiss" })[0]);
  await waitFor(() => expect(screen.getAllByRole("alert")).toHaveLength(1));
  expect(calls("dismiss_issue_error")).toEqual([{ id: 12 }]);
});

test("someone who may only read has no Dismiss", async () => {
  serve();
  render(
    <MeContext value={{ ...OWNER, access: "read" }}>
      <IssueErrors project="p" />
    </MeContext>,
  );
  await screen.findAllByRole("alert");
  expect(screen.queryByRole("button", { name: "Dismiss" })).toBeNull();
});
