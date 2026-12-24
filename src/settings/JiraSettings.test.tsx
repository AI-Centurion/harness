// Settings → Jira on the Mac: connecting, who is connected, and disconnecting.
import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test } from "vitest";
import { calls, serveJira } from "../jira/jira.helpers";
import { setJiraAccount } from "../jira/jiraAccount";
import { JiraSettings } from "./JiraSettings";

beforeEach(() => setJiraAccount(null));
const type = (label: string, value: string) => fireEvent.change(screen.getByLabelText(label), { target: { value } });
const connect = () => screen.getByRole<HTMLButtonElement>("button", { name: "Connect" });

test("connects with a site address, email and token once all three are typed, and shows a refusal", async () => {
  serveJira(false);
  render(<JiraSettings />);
  type("Site", " acme.atlassian.net ");
  type("Email", "sam@acme.example");
  expect(connect().disabled).toBe(true);
  type("API token", "wrong");
  expect(screen.getByLabelText<HTMLInputElement>("API token").type).toBe("password");
  fireEvent.click(connect());
  expect(await screen.findByText("Jira refused the email or API token.")).toBeTruthy();
  type("API token", "right");
  fireEvent.click(connect());
  expect(await screen.findByText("Connected")).toBeTruthy();
  for (const text of ["acme.atlassian.net", "Sam Lee", "sam@acme.example"]) expect(screen.getByText(text)).toBeTruthy();
  expect(calls("connect_jira").at(-1)).toEqual({ site: "acme.atlassian.net", email: "sam@acme.example", token: "right" });
});

test("Disconnect goes back to the form, and a failure to disconnect shows", async () => {
  let refuse = true;
  serveJira(true, {
    disconnect_jira: () => {
      if (refuse) throw "The Keychain is locked.";
    },
  });
  render(<JiraSettings />);
  const disconnect = await screen.findByRole("button", { name: "Disconnect" });
  fireEvent.click(disconnect);
  expect(await screen.findByText("The Keychain is locked.")).toBeTruthy();
  refuse = false;
  fireEvent.click(disconnect);
  expect(await screen.findByLabelText("Site")).toBeTruthy();
});
