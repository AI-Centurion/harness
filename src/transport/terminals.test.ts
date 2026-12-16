import { beforeEach, describe, expect, it, vi } from "vitest";
import { reply, hold, requests, FakeSocket, socket, doc, t, load, settle, wait, later, texts, kinds, show, loseMac, openTerminal } from "./transport.helpers";

vi.mock("@tauri-apps/api/core", () => ({ Channel: class {}, invoke: vi.fn(async (cmd: string) => `desktop ${cmd}`) }));

describe("terminals", () => {
  beforeEach(() => load());

  it("open a socket to the terminal's session at its size, and resolve once the Mac opens it", async () => {
    const ws = await openTerminal();
    expect(ws.url).toBe("ws://mac.tail.ts.net:4000/terminal?session=session-t1&rows=24&cols=80");
    expect(ws.binaryType).toBe("arraybuffer");
  });

  it("open over wss on an https page", async () => {
    await load({ protocol: "https:" });
    const ws = await openTerminal();
    expect(ws.url.startsWith("wss://mac.tail.ts.net:4000/terminal?")).toBe(true);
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
    socket().say({ error: "no such session" });
    await expect(opened).rejects.toBe("no such session");
  });

  it("send input and size while open, and drop input before", async () => {
    const opened = t.invoke("open_terminal", { id: "t1", session: "s", rows: 1, cols: 1, onOutput: {} });
    await t.invoke("write_terminal", { id: "t1", data: "early" });
    await t.invoke("write_terminal", { id: "nope", data: "x" });
    await t.invoke("resize_terminal", { id: "nope", rows: 1, cols: 1 });
    socket().open();
    await opened;
    await t.invoke("write_terminal", { id: "t1", data: "ls\r" });
    await t.invoke("resize_terminal", { id: "t1", rows: 30, cols: 100 });
    expect(socket().sent).toEqual(['{"data":"ls\\r"}', '{"rows":30,"cols":100}']);
  });

  it("that are not open can be closed by the app", async () => {
    await expect(t.invoke("close_terminal", { id: "none" })).resolves.toBeUndefined();
  });

  it("closed by the app close their socket without a record", async () => {
    const ws = await openTerminal();
    await t.invoke("close_terminal", { id: "t1" });
    await settle();
    expect(ws.closed).toBe(true);
    expect(kinds()).toEqual(["page load"]);
    expect(t.connection.trouble()).toBe(false);
  });

  it("whose socket closes before opening reject as unreachable, turn the bar red and check", async () => {
    const opened = t.invoke("open_terminal", { id: "t1", session: "s", rows: 1, cols: 1, onOutput: {} });
    reply("/sw.js", { status: 502 });
    socket().drop();
    await expect(opened).rejects.toBe(t.UNREACHABLE);
    await settle();
    expect(texts("terminal socket closed")).toEqual(["code 1006, not clean, before it opened"]);
    expect(texts("bar red")).toEqual(["a terminal socket closed"]);
    expect(texts("check failed")[0]).toContain("(socket closed)");
  });

  it("whose socket closes within 10 s of opening do not reload the page", async () => {
    const ws = await openTerminal();
    later(10_000);
    ws.drop(1000, true);
    await settle();
    expect(texts("terminal socket closed")).toEqual(["code 1000, clean, open for 10.0 s"]);
    expect(kinds()).not.toContain("reload");
    expect(texts("bar green")).toEqual(["a check succeeded"]);
  });

  it("whose socket closes after 10 s open reload the page once the Mac answers", async () => {
    const ws = await openTerminal();
    later(10_001);
    ws.drop();
    await settle();
    expect(texts("terminal socket closed")).toEqual(["code 1006, not clean, open for 10.0 s"]);
    expect(texts("reload")).toEqual(["a terminal socket had closed and the Mac answers"]);
  });

  it("whose socket closes once the Mac is lost leave the bar as it is", async () => {
    const ws = await openTerminal();
    await loseMac();
    const before = kinds().length;
    ws.drop();
    expect(kinds().slice(before)).toEqual(["terminal socket closed"]);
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
      expect(FakeSocket.all).toHaveLength(1);
    });

    it("are not pinged again while a ping waits, nor before they open", async () => {
      const ws = await openTerminal();
      t.invoke("open_terminal", { id: "t2", session: "s2", rows: 1, cols: 1, onOutput: {} });
      show(false);
      show(false);
      expect(ws.sent).toEqual(['{"ping":true}']);
      expect(socket().sent).toEqual([]);
    });

    it("that do not answer within 4 s get a new socket at the current size, which sends the input typed meanwhile", async () => {
      const ws = await openTerminal();
      await t.invoke("resize_terminal", { id: "t1", rows: 40, cols: 120 });
      show(false);
      await t.invoke("write_terminal", { id: "t1", data: "a" });
      await wait(3999);
      expect(FakeSocket.all).toHaveLength(1);
      await wait(1);
      expect(ws.closed).toBe(true);
      expect(ws.onmessage).toBeNull();
      expect(ws.onclose).toBeNull();
      const fresh = socket();
      expect(fresh.url).toBe("ws://mac.tail.ts.net:4000/terminal?session=session-t1&rows=40&cols=120");
      fresh.open();
      await settle();
      expect(texts("terminal socket not answering, reopened")).toEqual(["no answer to a ping within 4 s; 1 inputs typed meanwhile sent"]);
      expect(fresh.sent).toEqual(['{"data":"a"}']);
      await t.invoke("write_terminal", { id: "t1", data: "b" });
      expect(fresh.sent.at(-1)).toBe('{"data":"b"}');
      expect(kinds()).not.toContain("terminal socket closed");
    });

    it("that are hidden again before the 4 s send the input typed meanwhile on the same socket", async () => {
      const ws = await openTerminal();
      show(false);
      await t.invoke("write_terminal", { id: "t1", data: "a" });
      doc.hidden = true;
      await wait(4000);
      expect(FakeSocket.all).toHaveLength(1);
      expect(ws.sent).toEqual(['{"ping":true}', '{"data":"a"}']);
    });

    // The second "visible" sends no ping, as the first is still waiting; at 4 s the held input goes on the same socket.
    it("that were shown again since the ping keep their socket and send the input typed meanwhile", async () => {
      const ws = await openTerminal();
      show(false);
      later(1000);
      show(true);
      show(false);
      await t.invoke("write_terminal", { id: "t1", data: "a" });
      await wait(3999);
      expect(ws.sent).toEqual(['{"ping":true}']);
      await wait(1);
      expect(FakeSocket.all).toHaveLength(1);
      expect(ws.sent).toEqual(['{"ping":true}', '{"data":"a"}']);
    });

    it("that cannot reopen within 4 s turn the bar red and reload once the Mac answers", async () => {
      await openTerminal();
      show(false);
      await wait(4000);
      const fresh = socket();
      hold("/sw.js");
      await wait(4000);
      expect(texts("terminal socket not answering, could not reopen")).toEqual([
        "no answer to a ping within 4 s, and a new socket did not open within 4 s",
      ]);
      expect(fresh.closed).toBe(true);
      expect(fresh.onmessage).toBeNull();
      expect(texts("bar red")).toEqual(["a terminal socket stopped answering"]);
      expect(requests("/sw.js")).toHaveLength(2);
      expect(t.connection.trouble()).toBe(true);
    });

    it("that cannot reopen reload once the Mac answers", async () => {
      await openTerminal();
      show(false);
      await wait(4000);
      socket().say({ error: "gone" });
      await settle();
      expect(texts("terminal socket not answering, could not reopen")).toHaveLength(1);
      expect(texts("reload")).toEqual(["a terminal socket had closed and the Mac answers"]);
    });

    it("closed by the app while reopening are left closed, whether the new socket opens or not", async () => {
      await openTerminal("t1");
      await openTerminal("t2");
      show(false);
      await wait(4000);
      const [fresh1, fresh2] = FakeSocket.all.slice(-2);
      await t.invoke("close_terminal", { id: "t1" });
      await t.invoke("close_terminal", { id: "t2" });
      fresh1.open();
      fresh2.say({ error: "gone" });
      await settle();
      expect(fresh1.closed).toBe(true);
      expect(kinds().filter((k) => k.startsWith("terminal socket"))).toEqual([]);
    });

    it("opened again by the app while reopening close the socket the reopen made", async () => {
      await openTerminal();
      show(false);
      await wait(4000);
      const fresh = socket();
      const again = await openTerminal();
      fresh.open();
      await settle();
      expect(fresh.closed).toBe(true);
      expect(again.closed).toBe(false);
      expect(texts("terminal socket not answering, reopened")).toEqual([]);
    });

    it("closed by the app while pinged are not reopened", async () => {
      await openTerminal();
      show(false);
      await t.invoke("close_terminal", { id: "t1" });
      await wait(4000);
      expect(FakeSocket.all).toHaveLength(1);
    });
  });
});
