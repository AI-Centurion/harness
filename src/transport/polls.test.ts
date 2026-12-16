import { describe, expect, it, vi } from "vitest";
import { reply, hold, requests, t, load, settle, texts, kinds, show } from "./transport.helpers";

vi.mock("@tauri-apps/api/core", () => ({ Channel: class {}, invoke: vi.fn(async (cmd: string) => `desktop ${cmd}`) }));

describe("polls", () => {
  it("wait while the page is hidden, and go once the check on becoming visible answers", async () => {
    await load({ hidden: true });
    const answer = t.poll<string>("list_projects");
    reply("/call/list_projects", { status: 200, body: '"projects"' });
    await settle();
    expect(requests("/call/list_projects")).toHaveLength(0);
    const check = hold("/sw.js");
    show(false);
    await settle();
    expect(requests("/call/list_projects")).toHaveLength(0);
    check.answer(200);
    await expect(answer).resolves.toBe("projects");
    expect(kinds()).toEqual(["page load", "visible", "polls resumed"]);
  });

  it("wait on when the page is hidden again before that check answers", async () => {
    await load({ hidden: true });
    const answer = t.poll("list_projects");
    const check = hold("/sw.js");
    show(false);
    show(true);
    check.answer(200);
    await settle();
    expect(kinds()).not.toContain("polls resumed");
    expect(requests("/call/list_projects")).toHaveLength(0);
    show(false);
    await answer;
    expect(texts("polls resumed")).toHaveLength(1);
  });

  it("are shared while one with the same arguments waits", async () => {
    await load();
    const h = hold("/call/list_projects");
    const first = t.poll("list_projects", { a: 1 });
    expect(t.poll("list_projects", { a: 1 })).toBe(first);
    expect(t.poll("list_projects", { a: 2 })).not.toBe(first);
    await settle();
    h.answer(200, "1");
    await first;
    t.poll("list_projects", { a: 1 });
    await settle();
    expect(requests("/call/list_projects")).toHaveLength(3);
  });

  it("are not resumed by becoming visible when they were not paused", async () => {
    await load();
    show(false);
    await settle();
    expect(kinds()).not.toContain("polls resumed");
  });
});
