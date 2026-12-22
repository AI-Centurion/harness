import { act, fireEvent, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { afterEach, expect, test, vi } from "vitest";
import { RemoteConnection } from "./RemoteConnection";

afterEach(() => vi.useRealTimers());

test("the relay link shows once the Mac answers, and is checked again every second while it connects, then every 5", async () => {
  vi.useFakeTimers();
  let relay = { state: "connecting", error: null, retryIn: null };
  const ownRelay = { account: "Will's Account", signingIn: false, error: null };
  vi.mocked(invoke).mockImplementation((async () => ({ on: true, sharing: true, relay, relayOrigin: "https://harness-relay.x.workers.dev", ownRelay })) as typeof invoke);
  const { unmount } = render(<RemoteConnection settings={null} save={async () => true} />);
  expect(screen.queryByRole("status")).toBeNull();
  await act(async () => {});
  expect(screen.getByRole("status").textContent).toBe(" Connecting to the relay…");
  relay = { state: "connected", error: null, retryIn: null };
  await act(async () => void vi.advanceTimersByTime(1000));
  expect(screen.getByRole("status").textContent).toBe("Connected to the relay at harness-relay.x.workers.dev.");
  expect(vi.mocked(invoke).mock.calls).toEqual([["remote_access"], ["remote_access"]]);
  unmount();
  await act(async () => void vi.advanceTimersByTime(5000));
  expect(vi.mocked(invoke)).toHaveBeenCalledTimes(2);
});

test("with no answer from the Mac, no relay line shows", async () => {
  vi.mocked(invoke).mockRejectedValue("down");
  render(<RemoteConnection settings={null} save={async () => true} />);
  await act(async () => {});
  expect(screen.queryByRole("status")).toBeNull();
});

test("until a relay is set up, the tab says Pair phone comes after it, and setting one up shows its account", async () => {
  const relay = { state: "connected", error: null, retryIn: null };
  const none = { on: false, sharing: true, relay: { ...relay, state: "off" }, relayOrigin: null, ownRelay: { account: null, signingIn: false, error: null } };
  const made = { ...none, relay, relayOrigin: "https://harness-relay.x.workers.dev", ownRelay: { account: "Will's Account", signingIn: false, error: null } };
  vi.mocked(invoke).mockImplementation((async (cmd: string) => (cmd === "set_up_own_relay" ? made : none)) as typeof invoke);
  render(<RemoteConnection settings={null} save={async () => true} />);
  await act(async () => {});
  expect(screen.getByText(/Once it is set up, Pair phone shows/)).toBeTruthy();
  expect(screen.queryByRole("status")).toBeNull();
  await act(async () => void fireEvent.click(screen.getByRole("button", { name: "Run the relay on my free Cloudflare account" })));
  expect(screen.queryByText(/Once it is set up, Pair phone shows/)).toBeNull();
  expect(screen.getByText("Will's Account")).toBeTruthy();
  expect(screen.getByRole("status").textContent).toBe("Connected to the relay at harness-relay.x.workers.dev.");
});
