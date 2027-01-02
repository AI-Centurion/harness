// The iPhone Messages page: connecting, what macOS must allow first, and disconnecting.
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { afterEach, expect, test, vi } from "vitest";
import { IPhoneMessagesSettings } from "./IPhoneMessagesSettings";

afterEach(cleanup);

const UNLINKED = { state: "unlinked", code: null, account: null, error: null, missing_access: null };

async function show(status: object) {
  const answers: Record<string, unknown> = {
    iphone_messages_status: status,
    inbox_conversations: [{ id: 1, service: "iphone_messages", name: "Anna Kim", muted: true }],
  };
  vi.mocked(invoke).mockImplementation((async (cmd: string) => answers[cmd]) as typeof invoke);
  render(<IPhoneMessagesSettings showConnected={() => {}} />);
  await act(async () => {});
}

const commands = () => vi.mocked(invoke).mock.calls.map(([cmd]) => cmd);

test("connecting needs only the Connect button", async () => {
  await show(UNLINKED);
  expect(screen.queryByRole("button", { name: "Open System Settings" })).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Connect" }));
  await act(async () => {});
  expect(commands()).toContain("link_iphone_messages");
});

test("missing Full Disk Access shows one line, with a button to System Settings and a word about restarting", async () => {
  await show({ ...UNLINKED, missing_access: "full_disk_access" });
  expect(screen.getByText("Allow Full Disk Access")).toBeTruthy();
  expect(screen.getByText("Turn on Harness there, then restart Harness")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Open System Settings" }));
  await act(async () => {});
  expect(invoke).toHaveBeenCalledWith("open_iphone_messages_access", { access: "full_disk_access" });
});

test("a refused control of Messages shows while connected, beside Disconnect and the muted chats", async () => {
  await show({ ...UNLINKED, state: "connected", account: "Messages on this Mac", missing_access: "automation" });
  expect(screen.getByText("Allow Harness to control Messages")).toBeTruthy();
  expect(screen.getByText("Anna Kim")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Disconnect" }));
  expect(screen.getByText("Harness deletes its copy of your chats. The Messages app keeps them.")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Disconnect and delete" }));
  await act(async () => {});
  expect(commands()).toContain("unlink_iphone_messages");
});
