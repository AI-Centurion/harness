// Settings → Google: signing in with the browser, stopping that, and disconnecting.
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { afterEach, expect, test, vi } from "vitest";
import { GoogleSettings } from "./GoogleSettings";

afterEach(cleanup);

async function open(answers: Record<string, () => unknown>) {
  vi.mocked(invoke).mockImplementation((async (cmd: string) => answers[cmd]?.() ?? null) as typeof invoke);
  const showConnected = vi.fn();
  render(<GoogleSettings showConnected={showConnected} />);
  await act(async () => {});
  return showConnected;
}
const click = (name: string) => act(async () => void fireEvent.click(screen.getByRole("button", { name })));

test("a signed-in account shows its address, and Disconnect signs it out", async () => {
  const showConnected = await open({ google_status: () => ({ email: "jo@acme.test" }), google_sign_out: () => ({ email: null }) });
  expect(screen.getByText("jo@acme.test")).toBeTruthy();
  expect(showConnected).toHaveBeenLastCalledWith(true);
  await click("Disconnect");
  expect(screen.queryByText("jo@acme.test")).toBeNull();
  expect(showConnected).toHaveBeenLastCalledWith(false);
});

test("signing in waits for the browser, and can be cancelled", async () => {
  let refuse: (reason: string) => void = () => {};
  await open({
    google_status: () => ({ email: null }),
    google_sign_in: () => new Promise((_, reject) => (refuse = reject)),
    google_cancel_sign_in: () => refuse("The sign-in was cancelled."),
  });
  await click("Sign in with Google");
  expect(screen.getByText("Answer on Google's page in your browser")).toBeTruthy();
  await click("Cancel");
  expect(screen.getByText("The sign-in was cancelled.")).toBeTruthy();
  expect(screen.getByRole("button", { name: "Sign in with Google" })).toBeTruthy();
});
