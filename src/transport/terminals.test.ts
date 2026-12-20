import { beforeEach, describe, expect, it, vi } from "vitest";
import { harness, reply, hold, requests, FakeStream, stream, doc, t, load, settle, wait, later, texts, kinds, show, loseMac, openTerminal } from "./transport.helpers";

vi.mock("@tauri-apps/api/core", () => ({ Channel: class {}, invoke: vi.fn(async (cmd: string) => `desktop ${cmd}`) }));

describe("terminals", () => {
  beforeEach(() => load());

  it("open a stream to the terminal's session at its size, and resolve once the Mac opens it", async () => {
    const ws = await openTerminal();
    expect(ws.header).toEqual({ op: "terminal", session: "session-t1", rows: 24, cols: 80 });
  });

  it("pass output to the terminal", async () => {
    const output = { onmessage: vi.fn() };
    const ws = await openTerminal("t1", output);
    const bytes = new ArrayBuffer(2);
    ws.say(bytes);
    expect(output.onmessage).toHaveBeenCalledWith(bytes);
  });

  it("reject with the Mac's error when it cannot open the terminal", async () => {
    const opened = t.invoke("open_terminal", { id: "t1", session: "s", rows: 1, cols: 1, onOutput: {} });
    stream().say({ error: "no such session" });
    await expect(opened).rejects.toBe("no such session");
  });

  it("send input and size while open, and drop input before", async () => {
    const opened = t.invoke("open_terminal", { id: "t1", session: "s", rows: 1, cols: 1, onOutput: {} });
    await t.invoke("write_terminal", { id: "t1", data: "early" });
    await t.invoke("write_terminal", { id: "nope", data: "x" });
    await t.invoke("resize_terminal", { id: "nope", rows: 1, cols: 1 });
    stream().open();
    await opened;
    await t.invoke("write_terminal", { id: "t1", data: "ls\r" });
    await t.invoke("resize_terminal", { id: "t1", rows: 30, cols: 100 });
    expect(stream().sent).toEqual(['{"data":"ls\\r"}', '{"rows":30,"cols":100}']);
  });

  it("that are not open can be closed by the app", async () => {
    await expect(t.invoke("close_terminal", { id: "none" })).resolves.toBeUndefined();
  });

  it("closed by the app end their stream without a record", async () => {
    const ws = await openTerminal();
    await t.invoke("close_terminal", { id: "t1" });
    await settle();
    expect(ws.closed).toBe(true);
    expect(kinds()).toEqual(["page load"]);
    expect(t.connection.trouble()).toBe(false);
  });

  it("whose stream ends before opening reject as unreachable, turn the bar red and check", async () => {
    const opened = t.invoke("open_terminal", { id: "t1", session: "s", rows: 1, cols: 1, onOutput: {} });
    reply("ping", { status: 502 });
    stream().drop();
    await expect(opened).rejects.toBe(t.UNREACHABLE);
    await settle();
    expect(texts("terminal ended")).toEqual(["before it opened"]);
    expect(texts("bar red")).toEqual(["a terminal ended"]);
    expect(texts("check failed")[0]).toContain("(terminal ended)");
  });

  it("whose stream ends within 10 s of opening do not reload the page", async () => {
    const ws = await openTerminal();
    later(10_000);
    ws.drop();
    await settle();
    expect(texts("terminal ended")).toEqual(["open for 10.0 s"]);
    expect(kinds()).not.toContain("reload");
    expect(texts("bar green")).toEqual(["a check succeeded"]);
  });

  it("whose stream ends after 10 s open reload the page once the Mac answers", async () => {
    const ws = await openTerminal();
    later(10_001);
    ws.drop();
    await settle();
    expect(texts("terminal ended")).toEqual(["open for 10.0 s"]);
    expect(texts("reload")).toEqual(["a terminal had ended and the Mac answers"]);
  });

  it("whose stream ends once the Mac is lost leave the bar as it is", async () => {
    const ws = await openTerminal();
    await loseMac();
    const before = kinds().length;
    ws.drop();
    expect(kinds().slice(before)).toEqual(["terminal ended"]);
  });

  it("reload the page once a new tunnel replaced the one they were on", async () => {
    await openTerminal();
    harness.link.closed = true;
    await t.checkConnection();
    expect(texts("reload")).toEqual(["a terminal had ended and the Mac answers"]);
  });

  describe("on becoming visible", () => {
    it("are pinged, and input typed meanwhile is sent once they answer", async () => {
      const ws = await openTerminal();
      show(true);
      show(false);
      expect(ws.sent).toEqual(['{"ping":true}']);
      await t.invoke("write_terminal", { id: "t1", data: "a" });
      await t.invoke("write_terminal", { id: "t1", data: "b" });
      expect(ws.sent).toHaveLength(1);
      ws.say({ pong: true });
      expect(ws.sent.slice(1)).toEqual(['{"data":"a"}', '{"data":"b"}']);
      await wait(4000);
      expect(FakeStream.all).toHaveLength(1);
    });

    it("are not pinged again while a ping waits, nor before they open", async () => {
      const ws = await openTerminal();
      t.invoke("open_terminal", { id: "t2", session: "s2", rows: 1, cols: 1, onOutput: {} });
      show(false);
      show(false);
      expect(ws.sent).toEqual(['{"ping":true}']);
      expect(stream().sent).toEqual([]);
    });

    it("that do not answer within 4 s get a new stream at the current size, which sends the input typed meanwhile", async () => {
      const ws = await openTerminal();
      await t.invoke("resize_terminal", { id: "t1", rows: 40, cols: 120 });
      show(false);
      await t.invoke("write_terminal", { id: "t1", data: "a" });
      await wait(3999);
      expect(FakeStream.all).toHaveLength(1);
      await wait(1);
      expect(ws.closed).toBe(true);
      const fresh = stream();
      expect(fresh.header).toEqual({ op: "terminal", session: "session-t1", rows: 40, cols: 120 });
      fresh.open();
      await settle();
      expect(texts("terminal not answering, reopened")).toEqual(["no answer to a ping within 4 s; 1 inputs typed meanwhile sent"]);
      expect(fresh.sent).toEqual(['{"data":"a"}']);
      await t.invoke("write_terminal", { id: "t1", data: "b" });
      expect(fresh.sent.at(-1)).toBe('{"data":"b"}');
      expect(kinds()).not.toContain("terminal ended");
    });

    it("that are hidden again before the 4 s send the input typed meanwhile on the same stream", async () => {
      const ws = await openTerminal();
      show(false);
      await t.invoke("write_terminal", { id: "t1", data: "a" });
      doc.hidden = true;
      await wait(4000);
      expect(FakeStream.all).toHaveLength(1);
      expect(ws.sent).toEqual(['{"ping":true}', '{"data":"a"}']);
    });

    // The second "visible" sends no ping, as the first is still waiting; at 4 s the held input goes on the same stream.
    it("that were shown again since the ping keep their stream and send the input typed meanwhile", async () => {
      const ws = await openTerminal();
      show(false);
      later(1000);
      show(true);
      show(false);
      await t.invoke("write_terminal", { id: "t1", data: "a" });
      await wait(3999);
      expect(ws.sent).toEqual(['{"ping":true}']);
      await wait(1);
      expect(FakeStream.all).toHaveLength(1);
      expect(ws.sent).toEqual(['{"ping":true}', '{"data":"a"}']);
    });

    it("that cannot reopen within 4 s turn the bar red and reload once the Mac answers", async () => {
      await openTerminal();
      show(false);
      await wait(4000);
      const fresh = stream();
      hold("ping");
      await wait(4000);
      expect(texts("terminal not answering, could not reopen")).toEqual([
        "no answer to a ping within 4 s, and a new stream did not open within 4 s",
      ]);
      expect(fresh.closed).toBe(true);
      expect(texts("bar red")).toEqual(["a terminal stopped answering"]);
      expect(requests("ping")).toHaveLength(2);
      expect(t.connection.trouble()).toBe(true);
    });

    it("that cannot reopen reload once the Mac answers", async () => {
      await openTerminal();
      show(false);
      await wait(4000);
      stream().say({ error: "gone" });
      await settle();
      expect(texts("terminal not answering, could not reopen")).toHaveLength(1);
      expect(texts("reload")).toEqual(["a terminal had ended and the Mac answers"]);
    });

    it("closed by the app while reopening are left closed, whether the new stream opens or not", async () => {
      await openTerminal("t1");
      await openTerminal("t2");
      show(false);
      await wait(4000);
      const [fresh1, fresh2] = FakeStream.all.slice(-2);
      await t.invoke("close_terminal", { id: "t1" });
      await t.invoke("close_terminal", { id: "t2" });
      fresh1.open();
      fresh2.say({ error: "gone" });
      await settle();
      expect(fresh1.closed).toBe(true);
      expect(kinds().filter((k) => k.startsWith("terminal"))).toEqual([]);
    });

    it("opened again by the app while reopening close the stream the reopen made", async () => {
      await openTerminal();
      show(false);
      await wait(4000);
      const fresh = stream();
      const again = await openTerminal();
      fresh.open();
      await settle();
      expect(fresh.closed).toBe(true);
      expect(again.closed).toBe(false);
      expect(texts("terminal not answering, reopened")).toEqual([]);
    });

    it("closed by the app while pinged are not reopened", async () => {
      await openTerminal();
      show(false);
      await t.invoke("close_terminal", { id: "t1" });
      await wait(4000);
      expect(FakeStream.all).toHaveLength(1);
    });
  });
});
