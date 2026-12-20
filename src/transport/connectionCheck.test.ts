import { beforeEach, describe, expect, it, vi } from "vitest";
import { T0, harness, reply, hold, requests, doc, loc, t, load, settle, wait, later, entries, texts, kinds, show, loseMac } from "./transport.helpers";

vi.mock("@tauri-apps/api/core", () => ({ Channel: class {}, invoke: vi.fn(async (cmd: string) => `desktop ${cmd}`) }));

describe("the connection check", () => {
  beforeEach(() => load());

  it("pings through the tunnel with a 4 s time limit, and records nothing when all is well", async () => {
    const timeout = vi.spyOn(AbortSignal, "timeout");
    await t.checkConnection();
    expect(timeout).toHaveBeenCalledWith(4000);
    expect(requests("ping")).toEqual([[{ op: "ping" }]]);
    expect(kinds()).toEqual(["page load"]);
    expect(t.connection.trouble()).toBe(false);
  });

  it("shares one check between callers while it waits, and makes a new one after", async () => {
    const h = hold("ping");
    const first = t.checkConnection();
    expect(t.checkConnection()).toBe(first);
    h.answer(200);
    await first;
    await t.checkConnection();
    expect(requests("ping")).toHaveLength(2);
  });

  it("opens a new tunnel when the last one closed, and pings through it", async () => {
    const old = harness.link;
    old.closed = true;
    await t.checkConnection();
    expect(harness.connect).toHaveBeenCalledTimes(1);
    expect(harness.link).not.toBe(old);
    expect(kinds()).toEqual(["page load"]);
  });

  it("reloads when the Mac refuses a new tunnel, and keeps that check for later callers", async () => {
    harness.link.closed = true;
    harness.connect.mockRejectedValueOnce(Object.assign(new Error("removed"), { asking: false }));
    const first = t.checkConnection();
    await first;
    expect(texts("reload")).toEqual(["the Mac did not let this browser in again"]);
    expect(loc.reload).toHaveBeenCalledTimes(1);
    expect(t.checkConnection()).toBe(first);
  });

  it("counts a new tunnel that cannot open as a failed check", async () => {
    harness.link.closed = true;
    harness.connect.mockRejectedValueOnce(new Error("The relay is down."));
    await t.checkConnection();
    expect(entries("check failed").map((e) => e.fail)).toEqual(["no answer (Error: The relay is down.)"]);
    expect(loc.reload).not.toHaveBeenCalled();
  });

  it("records a failed check, turns the bar red, and retries after 2 s", async () => {
    const changed = vi.fn();
    t.connection.subscribe(changed);
    const h = hold("ping");
    const check = t.checkConnection("interval");
    later(150);
    h.answer(502);
    await check;
    const [failed] = entries("check failed");
    expect(failed.text).toBe("status 502, took 150 ms (interval); failure 1 of this run, 0 good checks before it");
    expect(failed.fail).toBe("status 502");
    expect(failed.ctx).toEqual({ online: true, visible: true, net: undefined, calls: 0, oldest: undefined, lastOk: undefined });
    expect(texts("bar red")).toEqual(["a check failed: status 502"]);
    expect(t.connection.trouble()).toBe(true);
    expect(changed).toHaveBeenCalledTimes(1);

    await wait(1999);
    expect(requests("ping")).toHaveLength(1);
    later(30);
    await wait(1);
    expect(requests("ping")).toHaveLength(2);
    expect(texts("check ok")).toEqual(["after 1 failed checks over 2.0 s; took 0 ms (retry timer)"]);
    expect(texts("bar green")).toEqual(["a check succeeded"]);
    expect(t.connection.trouble()).toBe(false);
    expect(changed).toHaveBeenCalledTimes(2);
  });

  it("names each kind of failure", async () => {
    reply("ping", { error: new TypeError("The link closed.") });
    await t.checkConnection();
    const limit = new AbortController();
    vi.spyOn(AbortSignal, "timeout").mockReturnValueOnce(limit.signal);
    hold("ping");
    const check = t.checkConnection();
    limit.abort();
    await check;
    expect(entries("check failed").map((e) => e.fail)).toEqual(["no answer (TypeError: The link closed.)", "timeout after 4 s"]);
  });

  it("counts a run of failures until more than 10 s pass without one", async () => {
    doc.hidden = true;
    reply("ping", { status: 502 }, { status: 502 }, { status: 502 });
    await t.checkConnection();
    later(10_000);
    await t.checkConnection();
    later(10_001);
    await t.checkConnection();
    expect(texts("check failed").map((s) => s.match(/failure (\d+)/)![1])).toEqual(["1", "2", "1"]);
  });

  it("keeps counting a run when the page is shown in the same millisecond as the last failure", async () => {
    reply("ping", { status: 502 }, { status: 502 });
    await t.checkConnection();
    show(false);
    await settle();
    expect(texts("check failed").map((s) => s.match(/failure (\d+)/)![1])).toEqual(["1", "2"]);
  });

  it("counts good checks between failures, and a good check ends the run", async () => {
    doc.hidden = true;
    reply("ping", { status: 502 }, { status: 200 }, { status: 200 }, { status: 502 }, { status: 502 });
    await t.checkConnection();
    await t.checkConnection();
    await t.checkConnection();
    later(300);
    await t.checkConnection();
    await t.checkConnection();
    expect(texts("check failed").map((s) => s.split("; ")[1])).toEqual([
      "failure 1 of this run, 0 good checks before it",
      "failure 1 of this run, 2 good checks before it",
      "failure 2 of this run, 0 good checks before it",
    ]);
    expect(entries("check failed")[1].ctx?.lastOk).toBe(300);
    expect(texts("check ok")).toHaveLength(1);
  });

  it("loses the Mac once the bar has been red for 10 s while visible", async () => {
    const changed = vi.fn();
    t.connection.subscribe(changed);
    reply("ping", { status: 502 });
    hold("ping");
    await t.checkConnection();
    await wait(9999);
    expect(t.connection.reachable()).toBe(true);
    await wait(1);
    expect(t.connection.reachable()).toBe(false);
    expect(entries("unreachable")).toMatchObject([{ text: "red for 10 s, 1 failed checks over 10.0 s; cancelling 0 waiting commands", since: T0 }]);
    expect(changed).toHaveBeenCalledTimes(2);
  });

  it("does not count time hidden towards the 10 s, and starts them again when visible", async () => {
    reply("ping", { status: 502 });
    await t.checkConnection();
    show(true);
    expect(entries("hidden").map((e) => e.text)).toEqual(["polls paused"]);
    await wait(20_000);
    expect(t.connection.reachable()).toBe(true);
    hold("ping");
    show(false);
    expect(kinds()).toContain("visible");
    await wait(9999);
    expect(t.connection.reachable()).toBe(true);
    await wait(1);
    expect(t.connection.reachable()).toBe(false);
  });

  it("does not start the 10 s for a failure while hidden, nor retry", async () => {
    doc.hidden = true;
    reply("ping", { status: 502 });
    await t.checkConnection();
    expect(t.connection.trouble()).toBe(true);
    await wait(20_000);
    expect(t.connection.reachable()).toBe(true);
    expect(requests("ping")).toHaveLength(1);
  });

  it("does not start the 10 s on becoming visible while green, or once the Mac is lost", async () => {
    show(true);
    show(false);
    await wait(20_000);
    expect(t.connection.reachable()).toBe(true);

    await loseMac();
    show(true);
    show(false);
    await wait(20_000);
    expect(texts("unreachable")).toHaveLength(1);
  });

  it("logs only every 12th failure after the first 10 once the Mac is lost, and stops retrying", async () => {
    reply("ping", { status: 502 });
    await t.checkConnection();
    doc.hidden = true;
    await wait(10_000);
    expect(t.connection.reachable()).toBe(false);
    for (let i = 2; i <= 30; i++) {
      reply("ping", { status: 502 });
      await t.checkConnection();
      later(1000);
    }
    expect(texts("check failed").map((s) => Number(s.match(/failure (\d+)/)![1]))).toEqual([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 12, 24]);
    expect(texts("bar red")).toHaveLength(1);
    doc.hidden = false;
    reply("ping", { status: 502 });
    await t.checkConnection();
    const asked = requests("ping").length;
    await wait(2000);
    expect(requests("ping")).toHaveLength(asked);
  });

  it("reloads when the Mac answers again after it was lost", async () => {
    const retry = await loseMac();
    retry.answer(200);
    await settle();
    expect(texts("reload")).toEqual(["the Mac answered again"]);
    expect(texts("bar green")).toEqual([]);
  });

  it("ignores a check that started before the page became visible", async () => {
    const before = hold("ping");
    t.checkConnection("interval");
    later(1);
    show(true);
    const visible = hold("ping");
    show(false);
    await settle();
    expect(requests("ping")).toHaveLength(2);
    before.answer(502);
    await settle();
    expect(kinds()).not.toContain("check failed");
    visible.answer(502);
    await settle();
    expect(texts("check failed")).toEqual(["status 502, took 0 ms (became visible); failure 1 of this run, 0 good checks before it"]);
  });

  it("starts a new run of failures once the page has been shown", async () => {
    reply("ping", { status: 502 });
    await t.checkConnection();
    later(1);
    show(true);
    reply("ping", { status: 502 });
    show(false);
    await settle();
    expect(texts("check failed").map((s) => s.match(/failure (\d+)/)![1])).toEqual(["1", "1"]);
  });
});
