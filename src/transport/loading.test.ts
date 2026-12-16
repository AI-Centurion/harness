import { describe, expect, it, vi } from "vitest";
import { reply, requests, doc, win, history, t, load, settle, wait, texts, kinds } from "./transport.helpers";

vi.mock("@tauri-apps/api/core", () => ({ Channel: class {}, invoke: vi.fn(async (cmd: string) => `desktop ${cmd}`) }));

describe("loading on a phone", () => {
  it("takes the pairing token out of the address and shows the welcome steps again", async () => {
    await load({ hash: "#0123456789abcdef0123456789abcdef" });
    expect(history.replaceState).toHaveBeenCalledWith(null, "", "/app?x=1");
    expect(localStorage.getItem(t.WELCOME_KEY)).toBeNull();
    expect(kinds()).toEqual(["page load"]);
  });

  it("leaves any other address alone", async () => {
    await load({ hash: "#not-a-token" });
    expect(history.replaceState).not.toHaveBeenCalled();
    expect(localStorage.getItem(t.WELCOME_KEY)).toBe("1");
  });

  it("makes random ids where the page is not a secure context", async () => {
    await load({ noRandomUUID: true });
    expect(crypto.randomUUID()).toMatch(/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/);
  });

  it("records the online and offline events and a page restored from the cache", async () => {
    await load();
    reply("/sw.js", { status: 502 });
    win.dispatchEvent(new Event("online"));
    await settle();
    win.dispatchEvent(new Event("offline"));
    win.dispatchEvent(Object.assign(new Event("pageshow"), { persisted: true }));
    win.dispatchEvent(Object.assign(new Event("pageshow"), { persisted: false }));
    expect(kinds()).toEqual(["page load", "online event", "check failed", "bar red", "offline event", "pageshow"]);
    expect(texts("check failed")[0]).toContain("(online event)");
  });

  it("checks every 5 seconds while visible, and not while hidden", async () => {
    await load();
    await wait(5000);
    expect(requests("/sw.js")).toHaveLength(1);
    doc.hidden = true;
    await wait(10_000);
    expect(requests("/sw.js")).toHaveLength(1);
  });
});
