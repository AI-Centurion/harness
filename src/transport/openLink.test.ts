import { beforeEach, describe, expect, it, vi } from "vitest";
import { harness, hold, t, load, loc, openTerminal, settle, show, wait, entries, FakeLink } from "./transport.helpers";

vi.mock("@tauri-apps/api/core", () => ({ Channel: class {}, invoke: vi.fn() }));

// A check whose 4 seconds run out while the new link is still opening.
async function checkThatTimesOut() {
  const limit = new AbortController();
  vi.spyOn(AbortSignal, "timeout").mockReturnValueOnce(limit.signal);
  const check = t.checkConnection();
  limit.abort();
  await check;
}

const signalOfTry = (n: number) => harness.connect.mock.calls[n][0] as AbortSignal;

describe("opening a new link", () => {
  let opened: (link: FakeLink) => void;

  beforeEach(async () => {
    await load();
    harness.link.closed = true;
    harness.connect.mockImplementation(() => new Promise((resolve) => (opened = resolve)));
  });

  it("goes on after a check timed out, and the next check waits for the same try", async () => {
    await checkThatTimesOut();
    expect(entries("check failed").map((e) => e.fail)).toEqual(["timeout after 4 s"]);
    const check = t.checkConnection();
    const link = new FakeLink();
    opened(link);
    await check;
    expect(harness.connect).toHaveBeenCalledTimes(1);
    expect(harness.link).toBe(link);
    expect(t.connection.trouble()).toBe(false);
  });

  it("is given up after 10 s, which closes its socket, and the next check starts another", async () => {
    await checkThatTimesOut();
    hold("ping");
    await wait(9_999);
    expect(signalOfTry(0).aborted).toBe(false);
    await wait(1);
    expect(signalOfTry(0).aborted).toBe(true);
    await wait(2_000);
    expect(harness.connect).toHaveBeenCalledTimes(2);
  });

  it("starts again when the page is shown, as the background may have killed the connection", async () => {
    await checkThatTimesOut();
    show(true);
    show(false);
    await settle();
    expect(signalOfTry(0).aborted).toBe(true);
    expect(harness.connect).toHaveBeenCalledTimes(2);
  });

  it("leaves a link that opened alone when the page is shown or 10 s pass", async () => {
    const check = t.checkConnection();
    opened(new FakeLink());
    await check;
    show(true);
    show(false);
    await wait(10_000);
    expect(signalOfTry(0).aborted).toBe(false);
    expect(harness.connect).toHaveBeenCalledTimes(1);
  });

  it("reloads for the terminals of the old link, also when the new one opened between two checks", async () => {
    harness.link.closed = false;
    await openTerminal();
    harness.link.closed = true;
    await checkThatTimesOut();
    opened(new FakeLink());
    await settle();
    expect(loc.reload).not.toHaveBeenCalled();
    await t.checkConnection();
    expect(loc.reload).toHaveBeenCalledTimes(1);
  });
});
