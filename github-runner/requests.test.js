import { mkdtempSync, readdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { ask, takeRequests } from "./requests.js";

describe("a request from a command to main.js", () => {
  it("gets what main.js answers, or its error", async () => {
    const folder = mkdtempSync(join(tmpdir(), "requests-"));
    const asked = ask(folder, { n: 2 }, { longest: 5000, unanswered: "No answer." });
    const answered = ask(folder, { n: -1 }, { longest: 5000, unanswered: "No answer." });
    takeRequests(folder, ({ n }) => {
      if (n < 0) throw new Error("Negative.");
      return n * 2;
    });
    expect(await asked).toBe(4);
    await expect(answered).rejects.toThrow("Negative.");
  });

  it("is taken back when nobody answers in time, so it never runs later", async () => {
    const folder = mkdtempSync(join(tmpdir(), "requests-"));
    await expect(ask(folder, {}, { longest: 200, unanswered: "No answer." })).rejects.toThrow("No answer.");
    expect(readdirSync(folder)).toEqual([]);
  });
});
