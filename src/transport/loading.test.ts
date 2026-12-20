import { describe, expect, it, vi } from "vitest";
import { reply, requests, doc, win, load, settle, wait, texts, kinds } from "./transport.helpers";

vi.mock("@tauri-apps/api/core", () => ({ Channel: class {}, invoke: vi.fn(async (cmd: string) => `desktop ${cmd}`) }));

describe("loading on a phone", () => {
  it("records the online and offline events and a page restored from the cache", async () => {
    await load();
    reply("ping", { status: 502 });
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
    expect(requests("ping")).toHaveLength(1);
    doc.hidden = true;
    await wait(10_000);
    expect(requests("ping")).toHaveLength(1);
  });
});
