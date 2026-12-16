import { beforeEach, describe, expect, it, vi } from "vitest";
import { reply, t, log, load, wait, texts, kinds, loseMac } from "./transport.helpers";

vi.mock("@tauri-apps/api/core", () => ({ Channel: class {}, invoke: vi.fn(async (cmd: string) => `desktop ${cmd}`) }));

describe("updates", () => {
  beforeEach(() => load());

  for (const cmd of ["restart_to_update", "restart_app"])
    it(`say the Mac is restarting when it is lost after ${cmd}, for up to 60 s`, async () => {
      await t.invoke(cmd);
      const changed = vi.fn();
      t.connection.subscribe(changed);
      await loseMac();
      expect(t.connection.restarting()).toBe(true);
      expect(texts("Mac restarting to update")).toHaveLength(1);
      await wait(59_999);
      expect(t.connection.restarting()).toBe(true);
      await wait(1);
      expect(t.connection.restarting()).toBe(false);
      expect(texts("Mac not back")).toEqual(["60 s after it began restarting to update"]);
      expect(changed).toHaveBeenCalledTimes(3);
    });

  for (const state of ["updating", "restarting"])
    it(`take the Mac's word when update_status says ${state}, and note its version`, async () => {
      reply("/call/update_status", { status: 200, body: JSON.stringify({ version: "1.2.3", status: { state } }) });
      await t.invoke("update_status");
      expect(log.logText()).toContain("Harness 1.2.3");
      await loseMac();
      expect(t.connection.restarting()).toBe(true);
    });

  it("stop expecting a restart when update_status says the Mac is idle", async () => {
    await t.invoke("restart_app");
    reply("/call/update_status", { status: 200, body: JSON.stringify({ status: { state: "idle" } }) });
    await t.invoke("update_status");
    await loseMac();
    expect(t.connection.restarting()).toBe(false);
  });

  it("note the version from an update_status that has no state", async () => {
    reply("/call/update_status", { status: 200, body: JSON.stringify({ version: "1.2.3" }) });
    await expect(t.invoke("update_status")).resolves.toEqual({ version: "1.2.3" });
    expect(log.logText()).toContain("Harness 1.2.3");
  });

  it("read nothing from an empty update_status, or from another command", async () => {
    await t.invoke("update_status");
    reply("/call/start", { status: 200, body: JSON.stringify({ version: "9.9.9", status: { state: "updating" } }) });
    await t.invoke("start");
    expect(log.logText()).toContain("version not known yet");
    await loseMac();
    expect(t.connection.restarting()).toBe(false);
    expect(kinds()).not.toContain("Mac restarting to update");
  });
});
