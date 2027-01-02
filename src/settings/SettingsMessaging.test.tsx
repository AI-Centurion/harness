// The pages of the messaging services: how each is linked, and its own muted conversations.
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { afterEach, expect, test, vi } from "vitest";
import { DiscordSettings } from "./DiscordSettings";
import { GmailSettings } from "./GmailSettings";
import { GoogleMessagesSettings } from "./GoogleMessagesSettings";
import { InstagramSettings } from "./InstagramSettings";
import { TeamsSettings } from "./TeamsSettings";
import { WhatsAppSettings } from "./WhatsAppSettings";

afterEach(cleanup);

const UNLINKED = { state: "unlinked", code: null, emoji: null, account: null, error: null };

async function show(page: React.ReactElement, status: object = UNLINKED) {
  const answers: Record<string, unknown> = {
    whatsapp_status: status,
    google_messages_status: status,
    instagram_status: status,
    telegram_status: status,
    discord_status: status,
    linkedin_status: status,
    gmail_status: status,
    teams_status: status,
    gmail_tab_emails: "primary",
    inbox_conversations: [
      { id: 1, service: "whatsapp", name: "Oak Street project", muted: true },
      { id: 2, service: "google_messages", name: "Tom Baker", muted: true },
      { id: 3, service: "google_messages", name: "Maria Smith", muted: false },
    ],
  };
  vi.mocked(invoke).mockImplementation((async (cmd: string) => answers[cmd]) as typeof invoke);
  render(page);
  await act(async () => {});
}

test("Google Messages is linked by signing in with Google only", async () => {
  await show(<GoogleMessagesSettings showConnected={() => {}} />);
  fireEvent.click(screen.getByRole("button", { name: "Sign in with Google" }));
  await act(async () => {});
  expect(vi.mocked(invoke).mock.calls.map(([cmd]) => cmd)).toContain("link_google_messages");
  expect(screen.queryByText(/QR/)).toBeNull();
});

test("Google Messages shows the emoji to tap on the phone", async () => {
  await show(<GoogleMessagesSettings showConnected={() => {}} />, { ...UNLINKED, state: "linking", emoji: "🦊" });
  expect(screen.getByText("🦊")).toBeTruthy();
});

test("Instagram is linked by signing in, after a warning that the account may be banned", async () => {
  await show(<InstagramSettings showConnected={() => {}} />);
  expect(screen.getByText(/may restrict or ban the account/)).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Sign in to Instagram" }));
  await act(async () => {});
  expect(vi.mocked(invoke).mock.calls.map(([cmd]) => cmd)).toContain("link_instagram");
});

test("Discord is linked by signing in, below a warning that Discord may close the account", async () => {
  await show(<DiscordSettings showConnected={() => {}} />);
  const warning = screen.getByText("Discord may close this account");
  const signIn = screen.getByRole("button", { name: "Sign in to Discord" });
  expect(warning.compareDocumentPosition(signIn) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  fireEvent.click(signIn);
  await act(async () => {});
  expect(vi.mocked(invoke).mock.calls.map(([cmd]) => cmd)).toContain("link_discord");
});

test("disconnecting Discord deletes Harness's copy after a second press, and Discord keeps the chats", async () => {
  await show(<DiscordSettings showConnected={() => {}} />, { ...UNLINKED, state: "connected", account: "Will Carter" });
  fireEvent.click(screen.getByRole("button", { name: "Disconnect" }));
  expect(screen.getByText("Harness deletes its copy of your chats. Discord keeps them.")).toBeTruthy();
  expect(invoke).not.toHaveBeenCalledWith("unlink_discord");
  fireEvent.click(screen.getByRole("button", { name: "Disconnect and delete" }));
  await act(async () => {});
  expect(vi.mocked(invoke).mock.calls.map(([cmd]) => cmd)).toContain("unlink_discord");
});

test("disconnecting Instagram says who keeps the chats, and deletes only after a second press", async () => {
  await show(<InstagramSettings showConnected={() => {}} />, { ...UNLINKED, state: "connected", account: "oakstreet" });
  fireEvent.click(screen.getByRole("button", { name: "Disconnect" }));
  expect(screen.getByText("Harness deletes its copy of your chats. Instagram keeps them.")).toBeTruthy();
  expect(invoke).not.toHaveBeenCalledWith("unlink_instagram");
  fireEvent.click(screen.getByRole("button", { name: "Disconnect and delete" }));
  await act(async () => {});
  expect(vi.mocked(invoke).mock.calls.map(([cmd]) => cmd)).toContain("unlink_instagram");
});

test("WhatsApp shows a code to scan", async () => {
  await show(<WhatsAppSettings showConnected={() => {}} />, { ...UNLINKED, state: "linking", code: "abc" });
  expect(screen.getByRole("img", { name: "QR code for linking WhatsApp" })).toBeTruthy();
});

test("each page lists its own service's muted conversations, and unmutes them", async () => {
  await show(<GoogleMessagesSettings showConnected={() => {}} />);
  expect(screen.queryByText("Oak Street project")).toBeNull();
  expect(screen.queryByText("Maria Smith")).toBeNull();
  expect(screen.getByText("Tom Baker")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Unmute" }));
  await act(async () => {});
  expect(invoke).toHaveBeenCalledWith("mute_inbox_conversation", { conversation: 2, muted: false });
});

test("Gmail is linked by signing in with Google, in the browser", async () => {
  await show(<GmailSettings showConnected={() => {}} />);
  expect(screen.queryByRole("combobox")).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Sign in with Google" }));
  await act(async () => {});
  expect(vi.mocked(invoke).mock.calls.map(([cmd]) => cmd)).toContain("link_gmail");
  cleanup();
  await show(<GmailSettings showConnected={() => {}} />, { ...UNLINKED, state: "linking" });
  expect(screen.getByText("Answer on Google's page in your browser.")).toBeTruthy();
});

test("with Gmail linked, the user picks which emails open a tab, and a choice that was not saved goes back", async () => {
  await show(<GmailSettings showConnected={() => {}} />, { ...UNLINKED, state: "connected", account: "will@acme.test" });
  const choice = screen.getByRole<HTMLSelectElement>("combobox", { name: "Emails that open a tab" });
  await act(async () => void fireEvent.change(choice, { target: { value: "inbox" } }));
  expect(invoke).toHaveBeenCalledWith("set_gmail_tab_emails", { emails: "inbox" });
  expect(choice.value).toBe("inbox");
  vi.mocked(invoke).mockImplementation((async (cmd: string) => (cmd === "set_gmail_tab_emails" ? Promise.reject("disk full") : "primary")) as typeof invoke);
  await act(async () => void fireEvent.change(choice, { target: { value: "none" } }));
  expect(screen.getByText("disk full")).toBeTruthy();
  expect(choice.value).toBe("primary");
});

test("signing out of Gmail says what goes, and does it only after a second press", async () => {
  await show(<GmailSettings showConnected={() => {}} />, { ...UNLINKED, state: "connected", account: "will@acme.test" });
  fireEvent.click(screen.getByRole("button", { name: "Sign out" }));
  expect(screen.getByText("Harness deletes its copy of your emails. Gmail keeps them.")).toBeTruthy();
  await act(async () => void fireEvent.click(screen.getByRole("button", { name: "Sign out and delete" })));
  expect(invoke).toHaveBeenCalledWith("unlink_gmail");
});

test("Keep leaves the account connected", async () => {
  await show(<InstagramSettings showConnected={() => {}} />, { ...UNLINKED, state: "connected", account: "oakstreet" });
  fireEvent.click(screen.getByRole("button", { name: "Disconnect" }));
  fireEvent.click(screen.getByRole("button", { name: "Keep" }));
  expect(screen.getByRole("button", { name: "Disconnect" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Disconnect and delete" })).toBeNull();
  expect(invoke).not.toHaveBeenCalledWith("unlink_instagram");
});

test("Teams says only work and school accounts work, signs in in the browser, and shows Microsoft's refusal", async () => {
  await show(<TeamsSettings showConnected={() => {}} />);
  expect(screen.getByText("Personal Microsoft accounts don't work")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Sign in with Microsoft" }));
  await act(async () => {});
  expect(vi.mocked(invoke).mock.calls.map(([cmd]) => cmd)).toContain("link_teams");
  cleanup();
  await show(<TeamsSettings showConnected={() => {}} />, { ...UNLINKED, state: "linking" });
  expect(screen.getByText("Answer on Microsoft's page in your browser.")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
  await act(async () => {});
  expect(vi.mocked(invoke).mock.calls.map(([cmd]) => cmd)).toContain("unlink_teams");
  cleanup();
  const refused = "Your organization's administrator has to approve Harness first. Ask them to approve it for Microsoft Teams, then sign in again.";
  await show(<TeamsSettings showConnected={() => {}} />, { ...UNLINKED, error: refused });
  expect(screen.getByText(refused)).toBeTruthy();
});

test("disconnecting Teams says Teams keeps the chats", async () => {
  await show(<TeamsSettings showConnected={() => {}} />, { ...UNLINKED, state: "connected", account: "will@contoso.test" });
  fireEvent.click(screen.getByRole("button", { name: "Disconnect" }));
  expect(screen.getByText("Harness deletes its copy of your chats. Teams keeps them.")).toBeTruthy();
});
