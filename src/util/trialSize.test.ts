import { describe, expect, it } from "vitest";
import { trialSize } from "./trialSize";

const KB = 1024;
const MB = 1024 * 1024;

describe("trialSize", () => {
  it("says unknown for a negative size", () => {
    expect(trialSize(-1)).toBe("unknown");
  });

  it("gives bytes from zero up to one under a kilobyte", () => {
    expect(trialSize(0)).toBe("0 B");
    expect(trialSize(KB - 1)).toBe("1023 B");
  });

  it("gives rounded kilobytes from one kilobyte up to one under a megabyte", () => {
    expect(trialSize(KB)).toBe("1 KB");
    expect(trialSize(1500)).toBe("1 KB");
    expect(trialSize(1600)).toBe("2 KB");
    expect(trialSize(MB - 1)).toBe("1024 KB");
  });

  it("gives rounded megabytes from one megabyte up", () => {
    expect(trialSize(MB)).toBe("1 MB");
    expect(trialSize(3 * MB)).toBe("3 MB");
    expect(trialSize(2.6 * MB)).toBe("3 MB");
  });
});
