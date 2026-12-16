import { beforeEach, describe, expect, it, vi } from "vitest";
import { reply, hold, t, load, settle, later, entries, kinds, show, openTerminal } from "./transport.helpers";

vi.mock("@tauri-apps/api/core", () => ({ Channel: class {}, invoke: vi.fn(async (cmd: string) => `desktop ${cmd}`) }));

describe("commands waiting when the page becomes visible", () => {
  beforeEach(() => load());

  async function closeOldSocket(openFor: number) {
    const ws = await openTerminal();
    later(openFor);
    hold("/sw.js");
    ws.drop();
  }

  it("are cancelled when a terminal socket had closed, and later commands still go", async () => {
    await closeOldSocket(10_001);
    hold("/call/start");
    const answer = t.invoke("start");
    await settle();
    show(true);
    show(false);
    await expect(answer).rejects.toBe(t.UNREACHABLE);
    expect(entries("commands cancelled")).toMatchObject([{ text: "1 still waiting when the page became visible", ctx: { calls: 1 } }]);
    expect(kinds()).not.toContain("command failed");
    reply("/call/next", { status: 200, body: '"ok"' });
    await expect(t.invoke("next")).resolves.toBe("ok");
  });

  it("are kept when no terminal socket had closed after 10 s open", async () => {
    await closeOldSocket(10_000);
    const h = hold("/call/start");
    const answer = t.invoke("start");
    await settle();
    show(false);
    h.answer(200, '"done"');
    await expect(answer).resolves.toBe("done");
    expect(kinds()).not.toContain("commands cancelled");
  });

  it("are not counted when there are none", async () => {
    await closeOldSocket(10_001);
    show(false);
    expect(kinds()).not.toContain("commands cancelled");
  });
});
