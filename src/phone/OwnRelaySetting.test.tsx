import { act, fireEvent, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { expect, test, vi } from "vitest";
import type { RemoteStatus } from "./remote";
import { OwnRelaySetting } from "./OwnRelaySetting";

const status = (account: string | null, error: string | null = null): RemoteStatus => ({
  on: true,
  sharing: true,
  relay: { state: account ? "connected" : "off", error: null, retryIn: null },
  relayOrigin: account ? "https://harness-relay.x.workers.dev" : null,
  ownRelay: { account, signingIn: false, error },
});
const click = (name: string) => fireEvent.click(screen.getByRole("button", { name }));

test("setting up the relay waits for the browser with a Cancel button, then gives the new status", async () => {
  let finish: (s: RemoteStatus) => void = () => {};
  vi.mocked(invoke).mockImplementation(((cmd: string) =>
    cmd === "set_up_own_relay" ? new Promise<RemoteStatus>((r) => (finish = r)) : Promise.resolve()) as typeof invoke);
  const setStatus = vi.fn();
  render(<OwnRelaySetting status={status(null)} setStatus={setStatus} />);
  click("Run the relay on my free Cloudflare account");
  click("Cancel");
  expect(vi.mocked(invoke).mock.calls).toEqual([["set_up_own_relay"], ["cancel_own_relay_sign_in"]]);
  await act(async () => finish(status("Will's Account")));
  expect(setStatus).toHaveBeenCalledWith(status("Will's Account"));
});

test("once set up, the account shows, and Sign in again sets it up anew", async () => {
  vi.mocked(invoke).mockResolvedValue(status("Other"));
  const setStatus = vi.fn();
  render(<OwnRelaySetting status={status("Will's Account")} setStatus={setStatus} />);
  expect(screen.getByText("Will's Account")).toBeTruthy();
  await act(async () => click("Sign in again"));
  expect(vi.mocked(invoke)).toHaveBeenCalledWith("set_up_own_relay");
  expect(setStatus).toHaveBeenCalledWith(status("Other"));
});

test("a failed sign-in, or a failed update of the deployed relay, shows why", async () => {
  vi.mocked(invoke).mockRejectedValue("Cloudflare sign-in was cancelled.");
  const first = render(<OwnRelaySetting status={status(null)} setStatus={() => {}} />);
  await act(async () => click("Run the relay on my free Cloudflare account"));
  expect(screen.getByText("Cloudflare sign-in was cancelled.")).toBeTruthy();
  first.unmount();
  render(<OwnRelaySetting status={status("Will's Account", "Your relay could not be updated.")} setStatus={() => {}} />);
  expect(screen.getByText("Your relay could not be updated.")).toBeTruthy();
});
