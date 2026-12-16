import { beforeEach, describe, expect, it, vi } from "vitest";
import { reply, hold, requests, doc, win, loc, t, load, wait, later, entries, texts, kinds, loseMac } from "./transport.helpers";

vi.mock("@tauri-apps/api/core", () => ({ Channel: class {}, invoke: vi.fn(async (cmd: string) => `desktop ${cmd}`) }));

describe("commands sent to the Mac", () => {
  beforeEach(() => load());

  it("post their arguments as JSON and resolve with the parsed answer", async () => {
    reply("/call/list_projects", { status: 200, body: '{"projects":[1]}' });
    await expect(t.invoke("list_projects", { all: true })).resolves.toEqual({ projects: [1] });
    const [[url, init]] = requests("/call/list_projects");
    expect(url).toBe("/call/list_projects");
    expect(init).toMatchObject({ method: "POST", headers: { "Content-Type": "application/json" }, body: '{"all":true}' });
    expect(init?.signal).toBeInstanceOf(AbortSignal);
  });

  it("post {} when given no arguments, and resolve null for an empty answer", async () => {
    await expect(t.invoke("ping")).resolves.toBeNull();
    expect(requests("/call/ping")[0][1]?.body).toBe("{}");
  });

  it("post bytes as they are, even for a command the phone handles itself", async () => {
    const bytes = new Uint8Array([1, 2, 3]);
    await t.invoke("save_attachment", bytes as never);
    await t.invoke("open_url", bytes as never);
    for (const url of ["/call/save_attachment", "/call/open_url"])
      expect(requests(url)[0][1]).toMatchObject({ headers: { "Content-Type": "application/octet-stream" }, body: bytes });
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
    expect(requests("/sw.js")).toHaveLength(0);
  });

  it("record HTTP 500 and over, and check the connection", async () => {
    const h = hold("/call/start");
    const answer = t.invoke("start");
    later(120);
    reply("/sw.js", { status: 502 });
    h.answer(500, '"boom"');
    await expect(answer).rejects.toBe("boom");
    expect(texts("command failed")).toEqual(["start: HTTP 500 after 120 ms"]);
    expect(texts("check failed")[0]).toContain("(failed command)");
  });

  it("reload to the pairing page on HTTP 401", async () => {
    reply("/call/start", { status: 401 });
    await expect(t.invoke("start")).rejects.toBeNull();
    expect(texts("reload")).toEqual(["not paired any more (HTTP 401 from a command)"]);
    expect(loc.reload).toHaveBeenCalledTimes(1);
  });

  it("on HTTP 423 say the Mac is being set up, and reload once a command goes through", async () => {
    const changed = vi.fn();
    t.connection.subscribe(changed);
    reply("/call/start", { status: 423 }, { status: 423 });
    await expect(t.invoke("start")).rejects.toBeNull();
    await expect(t.invoke("start")).rejects.toBeNull();
    expect(t.connection.settingUp()).toBe(true);
    expect(texts("Mac still being set up")).toEqual(["HTTP 423 from a command"]);
    expect(changed).toHaveBeenCalledTimes(1);

    doc.hidden = true;
    await wait(3000);
    expect(requests("/call/update_status")).toHaveLength(0);
    doc.hidden = false;
    reply("/call/update_status", { status: 423 });
    await wait(3000);
    expect(loc.reload).not.toHaveBeenCalled();
    await wait(3000);
    expect(texts("reload")).toEqual(["setup on the Mac finished"]);
  });

  it("reject as unreachable when the request fails, turn the bar red and check", async () => {
    const h = hold("/call/start");
    const answer = t.invoke("start");
    later(250);
    hold("/sw.js");
    h.fail(new TypeError("Failed to fetch"));
    await expect(answer).rejects.toBe(t.UNREACHABLE);
    expect(texts("command failed")).toEqual(["start: TypeError: Failed to fetch after 250 ms"]);
    expect(texts("bar red")).toEqual(["a command failed"]);
    expect(requests("/sw.js")).toHaveLength(1);
  });

  it("count as waiting until their answer has been read", async () => {
    const h = hold("/call/start");
    const answer = t.invoke("start");
    later(700);
    reply("/sw.js", { status: 502 }, { status: 502 }, { status: 502 });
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
