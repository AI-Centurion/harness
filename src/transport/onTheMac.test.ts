import { describe, expect, it, vi } from "vitest";
import { requestMock, doc, t, load, settle, kinds, show } from "./transport.helpers";

vi.mock("@tauri-apps/api/core", () => ({ Channel: class {}, invoke: vi.fn(async (cmd: string) => `desktop ${cmd}`) }));

describe("on the Mac", () => {
  it("sends commands and polls through Tauri", async () => {
    await load({ desktop: true });
    const core = await import("@tauri-apps/api/core");
    expect(t.isRemote).toBe(false);
    expect(t.invoke).toBe(core.invoke);
    await expect(t.poll("list_projects", { a: 1 })).resolves.toBe("desktop list_projects");
    expect(core.invoke).toHaveBeenCalledWith("list_projects", { a: 1 });
    expect(requestMock).not.toHaveBeenCalled();
    expect(kinds()).toEqual([]);
  });

  it("resolves shown at once while the window is visible, and once it becomes visible otherwise", async () => {
    await load({ desktop: true });
    await expect(t.shown()).resolves.toBeUndefined();
    doc.hidden = true;
    let done = false;
    t.shown().then(() => (done = true));
    show(true);
    await settle();
    expect(done).toBe(false);
    show(false);
    await settle();
    expect(done).toBe(true);
  });
});
