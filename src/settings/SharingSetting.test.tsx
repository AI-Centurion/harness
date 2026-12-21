import { act, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { afterEach, expect, test, vi } from "vitest";
import { SharingSetting } from "./SharingSetting";

afterEach(() => vi.useRealTimers());

test("the relay link shows under the sharing switch once the Mac answers, and is checked again every 5 seconds", async () => {
  vi.useFakeTimers();
  let relay = { state: "connecting", error: null, retryIn: null };
  const ownRelay = { available: false, account: null, signingIn: false, error: null };
  vi.mocked(invoke).mockImplementation((async () => ({ on: true, sharing: true, relay, relayOrigin: "https://relay.ai-centurion.io", ownRelay })) as typeof invoke);
  const { unmount } = render(<SharingSetting settings={null} setSettings={() => {}} />);
  expect(screen.queryByRole("status")).toBeNull();
  await act(async () => {});
  expect(screen.getByRole("status").textContent).toBe("Connecting to the relay…");
  relay = { state: "connected", error: null, retryIn: null };
  await act(async () => void vi.advanceTimersByTime(5000));
  expect(screen.getByRole("status").textContent).toBe("Connected to the relay at relay.ai-centurion.io.");
  expect(vi.mocked(invoke).mock.calls).toEqual([["remote_access"], ["remote_access"]]);
  unmount();
  await act(async () => void vi.advanceTimersByTime(5000));
  expect(vi.mocked(invoke)).toHaveBeenCalledTimes(2);
});

test("with no answer from the Mac, no relay line shows", async () => {
  vi.mocked(invoke).mockRejectedValue("down");
  render(<SharingSetting settings={null} setSettings={() => {}} />);
  await act(async () => {});
  expect(screen.queryByRole("status")).toBeNull();
});
