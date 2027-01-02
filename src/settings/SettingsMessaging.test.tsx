// The pages of the messaging services: how each is linked, and its own muted conversations.
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { afterEach, expect, test, vi } from "vitest";
import { GoogleMessagesSettings } from "./GoogleMessagesSettings";
import { InstagramSettings } from "./InstagramSettings";
import { WhatsAppSettings } from "./WhatsAppSettings";

afterEach(cleanup);

const UNLINKED = { state: "unlinked", code: null, emoji: null, account: null, error: null };

async function show(page: React.ReactElement, status: object = UNLINKED) {
  const answers: Record<string, unknown> = {
    whatsapp_status: status,
    google_messages_status: status,
    instagram_status: status,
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
  await show(<GoogleMessagesSettings showLinked={() => {}} />);
  fireEvent.click(screen.getByRole("button", { name: "Sign in with Google" }));
  await act(async () => {});
  expect(vi.mocked(invoke).mock.calls.map(([cmd]) => cmd)).toContain("link_google_messages");
  expect(screen.queryByText(/QR/)).toBeNull();
});

test("Google Messages shows the emoji to tap on the phone", async () => {
  await show(<GoogleMessagesSettings showLinked={() => {}} />, { ...UNLINKED, state: "linking", emoji: "🦊" });
  expect(screen.getByText("🦊")).toBeTruthy();
});

test("Instagram is linked by signing in, after a warning that the account may be banned", async () => {
  await show(<InstagramSettings showLinked={() => {}} />);
  expect(screen.getByText(/may restrict or ban the account/)).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Sign in to Instagram" }));
  await act(async () => {});
  expect(vi.mocked(invoke).mock.calls.map(([cmd]) => cmd)).toContain("link_instagram");
});

test("disconnecting Instagram says who keeps the chats, and deletes only after a second press", async () => {
  await show(<InstagramSettings showLinked={() => {}} />, { ...UNLINKED, state: "connected", account: "oakstreet" });
  fireEvent.click(screen.getByRole("button", { name: "Disconnect" }));
  expect(screen.getByText("Harness deletes its copy of your chats. Instagram keeps them.")).toBeTruthy();
  expect(invoke).not.toHaveBeenCalledWith("unlink_instagram");
  fireEvent.click(screen.getByRole("button", { name: "Disconnect and delete" }));
  await act(async () => {});
  expect(vi.mocked(invoke).mock.calls.map(([cmd]) => cmd)).toContain("unlink_instagram");
});

test("WhatsApp shows a code to scan", async () => {
  await show(<WhatsAppSettings showLinked={() => {}} />, { ...UNLINKED, state: "linking", code: "abc" });
  expect(screen.getByRole("img", { name: "QR code for linking WhatsApp" })).toBeTruthy();
});

test("each page lists its own service's muted conversations, and unmutes them", async () => {
  await show(<GoogleMessagesSettings showLinked={() => {}} />);
  expect(screen.queryByText("Oak Street project")).toBeNull();
  expect(screen.queryByText("Maria Smith")).toBeNull();
  expect(screen.getByText("Tom Baker")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Unmute" }));
  await act(async () => {});
  expect(invoke).toHaveBeenCalledWith("mute_inbox_conversation", { conversation: 2, muted: false });
});
