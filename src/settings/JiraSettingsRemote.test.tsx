// Settings → Jira on the phone: it shows the account, and connecting and disconnecting stay on the Mac.
import { render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { serveJira } from "../jira/jira.helpers";
import { setJiraAccount } from "../jira/jiraAccount";
import { JiraSettings } from "./JiraSettings";

vi.mock("../transport", async (original) => ({ ...(await original<typeof import("../transport")>()), isRemote: true }));

test("on the phone a connected account shows with no Disconnect button, and none points to the Mac", async () => {
  serveJira(true);
  const { unmount } = render(<JiraSettings />);
  expect(await screen.findByText("acme.atlassian.net")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Disconnect" })).toBeNull();
  unmount();
  setJiraAccount(null);
  serveJira(false);
  render(<JiraSettings />);
  expect(await screen.findByText("Not connected. You can connect Jira in Harness on your Mac.")).toBeTruthy();
  expect(screen.queryByLabelText("API token")).toBeNull();
});
