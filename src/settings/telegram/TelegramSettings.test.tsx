// The Telegram page: its API credentials, the QR code, and the two-step password.
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { afterEach, expect, test, vi } from "vitest";
import { TelegramSettings } from "../TelegramSettings";

afterEach(cleanup);

const UNLINKED = { state: "unlinked", code: null, account: null, error: null };
const WRONG = "That password is not right. Try again.";

async function show(status: object, answers: Record<string, (args?: Record<string, unknown>) => unknown> = {}) {
  const all: Record<string, (args?: Record<string, unknown>) => unknown> = {
    telegram_status: () => status,
    telegram_api_credentials: () => ({ api_id: null, api_hash_saved: false }),
    inbox_conversations: () => [{ id: 7, service: "telegram", name: "Family", muted: true }],
    ...answers,
  };
  vi.mocked(invoke).mockImplementation((async (cmd: string, args?: Record<string, unknown>) => all[cmd]?.(args)) as typeof invoke);
  render(<TelegramSettings showConnected={() => {}} />);
  await act(async () => {});
}

test("the API ID and hash are saved before signing in, and a saved hash is not shown", async () => {
  await show(UNLINKED);
  fireEvent.change(screen.getByLabelText("API ID"), { target: { value: "1234567" } });
  fireEvent.change(screen.getByLabelText("API hash"), { target: { value: "0123456789abcdef0123456789abcdef" } });
  await act(async () => void fireEvent.click(screen.getByRole("button", { name: "Save" })));
  expect(invoke).toHaveBeenCalledWith("save_telegram_api_credentials", { apiId: "1234567", apiHash: "0123456789abcdef0123456789abcdef" });
  cleanup();
  await show(UNLINKED, { telegram_api_credentials: () => ({ api_id: "1234567", api_hash_saved: true }) });
  expect(screen.getByLabelText<HTMLInputElement>("API ID").value).toBe("1234567");
  expect(screen.getByLabelText<HTMLInputElement>("API hash").placeholder).toBe("Saved");
  fireEvent.click(screen.getByRole("button", { name: "Sign in to Telegram" }));
  await act(async () => {});
  expect(invoke).toHaveBeenCalledWith("link_telegram");
});

test("signing in shows a QR code, then asks for the password with its hint", async () => {
  await show({ ...UNLINKED, state: "linking", code: "tg://login?token=abc" });
  expect(screen.getByRole("img", { name: "QR code for signing in to Telegram" })).toBeTruthy();
  cleanup();
  await show({ ...UNLINKED, state: "password", password_hint: "a horse" });
  expect(screen.getByLabelText<HTMLInputElement>("Password").placeholder).toBe("Hint: a horse");
  expect(screen.getByRole("button", { name: "Cancel" })).toBeTruthy();
});

test("a wrong password shows why and the field stays for another try", async () => {
  await show({ ...UNLINKED, state: "password" }, { submit_telegram_password: () => Promise.reject(WRONG) });
  fireEvent.change(screen.getByLabelText("Password"), { target: { value: "wrong horse" } });
  await act(async () => void fireEvent.click(screen.getByRole("button", { name: "Sign in" })));
  expect(invoke).toHaveBeenCalledWith("submit_telegram_password", { password: "wrong horse" });
  expect(screen.getByText(WRONG)).toBeTruthy();
  expect(screen.getByLabelText("Password")).toBeTruthy();
});

test("a signed-in account lists its muted chats and disconnects after a second press", async () => {
  await show({ ...UNLINKED, state: "connected", account: "Will Carter" });
  expect(screen.getByText("Family")).toBeTruthy();
  expect(screen.queryByLabelText("API ID")).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Disconnect" }));
  expect(screen.getByText("Harness deletes its copy of your chats. Telegram keeps them.")).toBeTruthy();
  await act(async () => void fireEvent.click(screen.getByRole("button", { name: "Disconnect and delete" })));
  expect(invoke).toHaveBeenCalledWith("unlink_telegram");
});
