// Settings → Remote work: the relay's state, setting it up, and what waits for it.
import { act, fireEvent, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { afterEach, expect, test, vi } from "vitest";
import { type RemoteStatus } from "../../phone/remote";
import { RemoteWorkPage } from "./RemoteWorkPage";

afterEach(() => vi.useRealTimers());

const CONNECTED = { state: "connected", error: null, retryIn: null } as const;
const own = (account: string | null, over: Partial<RemoteStatus["ownRelay"]> = {}): RemoteStatus["ownRelay"] => ({
  account,
  signingIn: false,
  error: null,
  signInNeeded: false,
  ...over,
});
const none: RemoteStatus = { on: false, sharing: true, relay: { ...CONNECTED, state: "off" }, relayOrigin: null, ownRelay: own(null) } as RemoteStatus;
const made: RemoteStatus = { ...none, on: true, relay: CONNECTED, relayOrigin: "https://harness-relay.x.workers.dev", ownRelay: own("Will's Account") } as RemoteStatus;

async function show(answers: Record<string, () => unknown>) {
  vi.mocked(invoke).mockImplementation((async (cmd: string) => (cmd in answers ? answers[cmd]() : cmd.startsWith("list_") || cmd.startsWith("repositories_") ? [] : null)) as typeof invoke);
  const page = render(<RemoteWorkPage settings={null} save={async () => true} />);
  await act(async () => {});
  return page;
}
const checks = () => vi.mocked(invoke).mock.calls.filter(([c]) => c === "remote_access").length;
const click = (name: string) => act(async () => void fireEvent.click(screen.getByRole("button", { hidden: true, name })));

test("the relay is checked again every second while it connects, then every 5", async () => {
  vi.useFakeTimers();
  let status: RemoteStatus = { ...made, relay: { ...CONNECTED, state: "connecting" } } as RemoteStatus;
  const { unmount } = await show({ remote_access: () => status });
  expect(screen.getByRole("status").textContent).toBe("Connecting");
  status = made;
  await act(async () => void vi.advanceTimersByTime(1000));
  expect(screen.getByRole("status").textContent).toBe("Connected");
  expect(screen.getByRole("status").title).toBe("Connected to the relay at harness-relay.x.workers.dev.");
  expect(checks()).toBe(2);
  await act(async () => void vi.advanceTimersByTime(4000));
  expect(checks()).toBe(2);
  unmount();
  await act(async () => void vi.advanceTimersByTime(5000));
  expect(checks()).toBe(2);
});

test("with no answer from the Mac, no relay state shows", async () => {
  await show({ remote_access: () => Promise.reject("down") });
  expect(screen.queryByRole("status")).toBeNull();
  expect(screen.queryByText("Needs the relay")).toBeNull();
});

test("sharing and GitHub runners wait for the relay, and setting one up shows its account", async () => {
  let finish: (status: RemoteStatus) => void = () => {};
  await show({ remote_access: () => none, set_up_own_relay: () => new Promise<RemoteStatus>((r) => (finish = r)) });
  expect(screen.getAllByText("Needs the relay")).toHaveLength(2);
  await click("Set up relay");
  await click("Cancel");
  expect(vi.mocked(invoke)).toHaveBeenCalledWith("cancel_own_relay_sign_in");
  await act(async () => finish(made));
  expect(screen.queryByText("Needs the relay")).toBeNull();
  expect(screen.getByText("Will's Account")).toBeTruthy();
  expect(screen.getByRole("switch", { name: "Remote Harness sharing" })).toBeTruthy();
});

test("a sign-in that fails shows why", async () => {
  await show({ remote_access: () => none, set_up_own_relay: () => Promise.reject("Cloudflare sign-in was cancelled.") });
  await click("Set up relay");
  expect(screen.getByText("Cloudflare sign-in was cancelled.")).toBeTruthy();
});

test("an update that fails is tried again without a Sign in button", async () => {
  await show({ remote_access: () => ({ ...made, ownRelay: own("Will's Account", { error: "Your relay could not be updated." }) }) });
  expect(screen.getByText("Your relay could not be updated. Harness keeps trying.")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Sign in" })).toBeNull();
});

test("Sign in shows only when Cloudflare wants a new sign-in", async () => {
  await show({ remote_access: () => ({ ...made, ownRelay: own("Will's Account", { error: "Sign in again.", signInNeeded: true }) }), set_up_own_relay: () => made });
  expect(screen.getByRole("status").textContent).toBe("Sign-in expired");
  await click("Sign in");
  expect(vi.mocked(invoke)).toHaveBeenCalledWith("set_up_own_relay");
  expect(screen.getByRole("status").textContent).toBe("Connected");
});

test("the help moves a relay that is set up to another account", async () => {
  await show({ remote_access: () => made, set_up_own_relay: () => ({ ...made, ownRelay: own("Other") }) });
  await click("Move to another account");
  expect(screen.getByText("Other")).toBeTruthy();
});
