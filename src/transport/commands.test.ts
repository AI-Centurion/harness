import { beforeEach, describe, expect, it, vi } from "vitest";
import { reply, hold, requests, win, t, load, later, entries, texts, kinds, loseMac } from "./transport.helpers";

vi.mock("@tauri-apps/api/core", () => ({ Channel: class {}, invoke: vi.fn(async (cmd: string) => `desktop ${cmd}`) }));

describe("commands sent to the Mac", () => {
  beforeEach(() => load());

  it("send their arguments as JSON and resolve with the parsed answer", async () => {
    reply("/call/list_projects", { status: 200, body: '{"projects":[1]}' });
    await expect(t.invoke("list_projects", { all: true })).resolves.toEqual({ projects: [1] });
    const [[header, body]] = requests("/call/list_projects");
    expect(header).toEqual({ op: "call", cmd: "list_projects" });
    expect(new TextDecoder().decode(body)).toBe('{"all":true}');
  });

  it("send {} when given no arguments, and resolve null for an empty answer", async () => {
    await expect(t.invoke("ping")).resolves.toBeNull();
    expect(new TextDecoder().decode(requests("/call/ping")[0][1])).toBe("{}");
  });

  it("send bytes as an attachment, even for a command the phone handles itself", async () => {
    const bytes = new Uint8Array([1, 2, 3]);
    await t.invoke("save_attachment", bytes as never);
    await t.invoke("open_url", bytes as never);
    expect(requests("attach").map(([, body]) => body)).toEqual([bytes, bytes]);
    expect(win.open).not.toHaveBeenCalled();
  });

  it("send a command named like an Object key to the Mac", async () => {
    await t.invoke("toString");
    expect(requests("/call/toString")).toHaveLength(1);
  });

  it("reject with the Mac's error for a status that is not OK", async () => {
    reply("/call/start", { status: 400, body: '"bad project"' });
    await expect(t.invoke("start")).rejects.toBe("bad project");
    reply("/call/start", { status: 499 });
    await expect(t.invoke("start")).rejects.toBeNull();
    expect(kinds()).toEqual(["page load"]);
    expect(requests("ping")).toHaveLength(0);
  });

  it("record HTTP 500 and over, and check the connection", async () => {
    const h = hold("/call/start");
    const answer = t.invoke("start");
    later(120);
    reply("ping", { status: 502 });
    h.answer(500, '"boom"');
    await expect(answer).rejects.toBe("boom");
    expect(texts("command failed")).toEqual(["start: HTTP 500 after 120 ms"]);
    expect(texts("check failed")[0]).toContain("(failed command)");
  });

  it("reject as unreachable when the request fails, turn the bar red and check", async () => {
    const h = hold("/call/start");
    const answer = t.invoke("start");
    later(250);
    hold("ping");
    h.fail(new TypeError("Failed to fetch"));
    await expect(answer).rejects.toBe(t.UNREACHABLE);
    expect(texts("command failed")).toEqual(["start: TypeError: Failed to fetch after 250 ms"]);
    expect(texts("bar red")).toEqual(["a command failed"]);
    expect(requests("ping")).toHaveLength(1);
  });

  it("count as waiting until their answer has been read", async () => {
    const h = hold("/call/start");
    const answer = t.invoke("start");
    later(700);
    reply("ping", { status: 502 }, { status: 502 }, { status: 502 });
    await t.checkConnection();
    expect(entries("check failed")[0].ctx).toMatchObject({ calls: 1, oldest: 700 });
    h.answer(200, "1");
    await answer;
    await t.checkConnection();
    expect(entries("check failed")[1].ctx).toMatchObject({ calls: 0, oldest: undefined });
    const failing = hold("/call/start");
    const next = t.invoke("start");
    failing.fail(new TypeError("Failed to fetch"));
    await expect(next).rejects.toBe(t.UNREACHABLE);
    await t.checkConnection();
    expect(entries("check failed").at(-1)?.ctx).toMatchObject({ calls: 0 });
  });

  it("are cancelled without a record of each when the Mac is lost", async () => {
    hold("/call/start");
    // The expectation is attached first: the command is rejected during loseMac's 10 s.
    const rejected = expect(t.invoke("start")).rejects.toBe(t.UNREACHABLE);
    await loseMac();
    await rejected;
    expect(kinds()).not.toContain("command failed");
  });
});
