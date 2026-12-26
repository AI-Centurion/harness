import { beforeEach, describe, expect, it, vi } from "vitest";
import { reply, hold, requests, win, loc, tab, t, load, settle } from "./transport.helpers";

vi.mock("@tauri-apps/api/core", () => ({ Channel: class {}, invoke: vi.fn(async (cmd: string) => `desktop ${cmd}`) }));

describe("links", () => {
  beforeEach(() => load());

  it("open in a new tab with no opener", async () => {
    await t.invoke("open_url", { url: "https://example.com/a" });
    expect(win.open).toHaveBeenCalledWith("", "_blank");
    expect(tab).toEqual({ opener: null, location: { href: "https://example.com/a" }, close: expect.any(Function) });
  });

  it("open in this tab when the new tab is blocked", async () => {
    win.open.mockReturnValue(null);
    await t.invoke("open_url", { url: "http://example.com/a" });
    expect(loc.href).toBe("http://example.com/a");
  });

  it("to localhost open as they are: the phone cannot reach the Mac's ports", async () => {
    await t.invoke("open_url", { url: "http://localhost:4321/docs?a=1#top" });
    expect(tab?.location.href).toBe("http://localhost:4321/docs?a=1#top");
  });

  it("to other hosts are left unchanged", async () => {
    await t.invoke("open_url", { url: "https://example.com:8443/a?b=1" });
    expect(tab?.location.href).toBe("https://example.com:8443/a?b=1");
  });

  it("are refused unless http or https", async () => {
    await expect(t.invoke("open_url", { url: "file:///etc/passwd" })).rejects.toBe("not an http(s) link: file:///etc/passwd");
    expect(win.open).not.toHaveBeenCalled();
  });

  it("to a pull request open the tab before asking the Mac, then send it there", async () => {
    const h = hold("/call/pull_request_url");
    const opened = t.invoke("open_pull_request", { project: "p" });
    expect(win.open).toHaveBeenCalledWith("", "_blank");
    await settle();
    expect(new TextDecoder().decode(requests("/call/pull_request_url")[0][1])).toBe('{"project":"p"}');
    h.answer(200, '"https://github.com/o/r/pull/1"');
    await opened;
    expect(tab?.location.href).toBe("https://github.com/o/r/pull/1");
    expect(tab?.opener).toBeNull();
    expect(win.open).toHaveBeenCalledTimes(1);
  });

  it("to a server open at the address the Mac gives this phone", async () => {
    reply("/call/server_page_link", { status: 200, body: '"https://harness-server-pages.x.workers.dev/__harness/open#t.k"' });
    await t.invoke("open_server", { id: 3 });
    expect(new TextDecoder().decode(requests("/call/server_page_link")[0][1])).toBe('{"id":3}');
    expect(tab?.location.href).toBe("https://harness-server-pages.x.workers.dev/__harness/open#t.k");
    expect(tab?.opener).toBeNull();
  });

  it("to a pull request close the tab and reject when the Mac has none", async () => {
    reply("/call/pull_request_url", { status: 404, body: '"no pull request"' });
    await expect(t.invoke("open_pull_request", {})).rejects.toBe("no pull request");
    expect(tab?.close).toHaveBeenCalledTimes(1);
  });

  it("to a pull request reject with the Mac's error when the tab was blocked", async () => {
    win.open.mockReturnValue(null);
    reply("/call/pull_request_url", { status: 404, body: '"no pull request"' });
    await expect(t.invoke("open_pull_request", {})).rejects.toBe("no pull request");
    reply("/call/pull_request_url", { status: 200, body: '"https://github.com/o/r/pull/2"' });
    await t.invoke("open_pull_request", {});
    expect(loc.href).toBe("https://github.com/o/r/pull/2");
  });
});
