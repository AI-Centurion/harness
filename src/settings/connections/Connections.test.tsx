// Settings → Connections: checking a service adds its settings page, unchecking removes it.
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { setJiraAccount } from "../../jira/jiraAccount";
import { stubDialogElement } from "../../test/dialogElement";
import { SettingsDialog } from "../SettingsDialog";

const UNLINKED = { state: "unlinked", code: null, emoji: null, account: null, error: null };
const SLACK = { workspace: null, mentions: false, needs_resign_in: false, reaction: "", muted_senders: [] };
const SIGNED_IN = { ...SLACK, workspace: { team_id: "T1", team: "Acme", url: "", user_id: "U1", user: "sam", expires_at: 0 } };

beforeEach(() => {
  localStorage.clear();
  setJiraAccount(null);
  stubDialogElement();
});
afterEach(cleanup);

async function open(more: Record<string, () => unknown> = {}) {
  const answers: Record<string, () => unknown> = {
    messaging_enabled: () => true,
    slack_status: () => SLACK,
    slack_sign_out: () => SLACK,
    jira_account: () => null,
    whatsapp_status: () => UNLINKED,
    google_messages_status: () => UNLINKED,
    instagram_status: () => UNLINKED,
    messenger_status: () => UNLINKED,
    telegram_status: () => UNLINKED,
    discord_status: () => UNLINKED,
    linkedin_status: () => UNLINKED,
    gmail_status: () => UNLINKED,
    google_status: () => ({ email: null }),
    inbox_conversations: () => [],
    list_claude_accounts: () => [],
    list_paused_claude_accounts: () => [],
    list_claude_account_thresholds: () => ({}),
    get_settings: () => new Promise(() => {}),
    ...more,
  };
  vi.mocked(invoke).mockImplementation((async (cmd: string) => answers[cmd]?.()) as typeof invoke);
  render(<SettingsDialog onClose={() => {}} onSaved={() => {}} />);
  await act(async () => {});
  fireEvent.click(screen.getByRole("tab", { name: "Connections" }));
}
const called = () => vi.mocked(invoke).mock.calls.map(([cmd]) => cmd);
const pages = () => screen.getAllByRole("tab").map((t) => t.textContent);
const servicePages = () => pages().slice(pages().indexOf("Connections") + 1);
const click = async (role: string, name: string) => {
  fireEvent.click(screen.getByRole(role, { name }));
  await act(async () => {});
};
const services = (group: string) => within(screen.getByRole("region", { name: group })).getAllByRole("checkbox").map((c) => c.getAttribute("aria-label"));

test("checking a service adds its page, which stays the next time Settings opens, and unchecking removes it", async () => {
  await open();
  expect(servicePages()).toEqual([]);
  await click("checkbox", "WhatsApp");
  await click("checkbox", "Slack");
  expect(servicePages()).toEqual(["Slack", "WhatsApp"]);
  cleanup();
  await open();
  expect(servicePages()).toEqual(["Slack", "WhatsApp"]);
  await click("checkbox", "WhatsApp");
  expect(servicePages()).toEqual(["Slack"]);
  // Unchecking also stops a sign-in under way.
  expect(called()).toContain("unlink_whatsapp");
});

test("a connected service is disconnected on its own page, after which it can be unchecked", async () => {
  await open({ slack_status: () => SIGNED_IN });
  expect(servicePages()).toEqual(["Slack"]);
  expect(screen.getByRole<HTMLInputElement>("checkbox", { name: "Slack" }).disabled).toBe(true);
  expect(screen.queryByRole("button", { name: "Disconnect" })).toBeNull();
  await click("tab", "Slack");
  await click("button", "Disconnect");
  expect(called()).toContain("slack_sign_out");
  await click("tab", "Connections");
  expect(servicePages()).toEqual(["Slack"]);
  await click("checkbox", "Slack");
  expect(servicePages()).toEqual([]);
});

test("a service whose state cannot be read has its page", async () => {
  await open({ slack_status: () => Promise.reject("no answer"), jira_account: () => Promise.reject("no answer") });
  expect(servicePages()).toContain("Slack");
});

test("unchecking a messaging service whose state cannot be read does not disconnect it", async () => {
  await open({ whatsapp_status: () => Promise.reject("no answer") });
  await click("checkbox", "WhatsApp");
  expect(servicePages()).toEqual([]);
  expect(called()).not.toContain("unlink_whatsapp");
});

test.each([
  ["off", () => false],
  ["not known", () => Promise.reject("no answer")],
])("with messaging %s, only Slack and Jira are listed", async (_, messaging_enabled) => {
  await open({ messaging_enabled });
  expect(services("Services")).toEqual(["Slack", "Jira"]);
  expect(screen.queryByText("Coming soon")).toBeNull();
});

test("the services planned cannot be checked", async () => {
  await open();
  expect(services("Coming soon")).toContain("Outlook");
  expect(services("Coming soon")).not.toContain("Telegram");
  expect(services("Services")).toContain("Telegram");
  expect(services("Coming soon")).not.toContain("Microsoft Teams");
  expect(services("Services")).toContain("Microsoft Teams");
  expect(services("Coming soon")).not.toContain("Discord");
  expect(services("Services")).toContain("Discord");
  for (const box of within(screen.getByRole("region", { name: "Coming soon" })).getAllByRole<HTMLInputElement>("checkbox")) expect(box.disabled).toBe(true);
});

test("saved checks that cannot be read count as none", async () => {
  localStorage.setItem("checkedConnections", "not JSON");
  await open();
  expect(servicePages()).toEqual([]);
});
