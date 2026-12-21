import { act, fireEvent, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { expect, test, vi } from "vitest";
import type { RemoteStatus } from "../phone";
import { OwnRelaySetting } from "./OwnRelaySetting";

const status = (account: string | null, error: string | null = null): RemoteStatus => ({
  on: true,
  sharing: true,
  relay: { state: "connected", error: null, retryIn: null },
  relayOrigin: account ? "https://harness-relay.x.workers.dev" : "https://relay.ai-centurion.io",
  ownRelay: { available: true, account, signingIn: false, error },
});

test("on the shared relay, setting up an own relay waits for the browser with a Cancel button, then shows the account", async () => {
  let finish: (s: RemoteStatus) => void = () => {};
  vi.mocked(invoke).mockImplementation(((cmd: string) =>
    cmd === "set_up_own_relay" ? new Promise<RemoteStatus>((r) => (finish = r)) : Promise.resolve()) as typeof invoke);
  const setStatus = vi.fn();
  render(<OwnRelaySetting status={status(null)} setStatus={setStatus} />);
  expect(screen.getByText(/pair your phones again/)).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Run the relay on my free Cloudflare account" }));
  fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
  expect(vi.mocked(invoke).mock.calls).toEqual([["set_up_own_relay"], ["cancel_own_relay_sign_in"]]);
  await act(async () => finish(status("Will's Account")));
  expect(setStatus).toHaveBeenCalledWith(status("Will's Account"));
});

test("on an own relay, the account shows with the way back to the shared relay", async () => {
  vi.mocked(invoke).mockResolvedValue(status(null));
  const setStatus = vi.fn();
  render(<OwnRelaySetting status={status("Will's Account")} setStatus={setStatus} />);
  expect(screen.getByText("Will's Account")).toBeTruthy();
  await act(async () => fireEvent.click(screen.getByRole("button", { name: "Use the shared relay" })));
  expect(vi.mocked(invoke)).toHaveBeenCalledWith("use_shared_relay");
  expect(setStatus).toHaveBeenCalledWith(status(null));
});

test("a failed sign-in, or a failed update of the deployed relay, shows why", async () => {
  vi.mocked(invoke).mockRejectedValue("Cloudflare sign-in was cancelled.");
  const { rerender } = render(<OwnRelaySetting status={status(null)} setStatus={() => {}} />);
  await act(async () => fireEvent.click(screen.getByRole("button", { name: "Run the relay on my free Cloudflare account" })));
  expect(screen.getByText("Cloudflare sign-in was cancelled.")).toBeTruthy();
  rerender(<OwnRelaySetting status={status("Will's Account", "Your relay on Cloudflare could not be updated.")} setStatus={() => {}} />);
  expect(screen.getByText("Cloudflare sign-in was cancelled.")).toBeTruthy();
});
