import { expect, it } from "vitest";
import { byMinor } from "./about";

it("folds patches into their minor, newest first, keeping group order", () => {
  const out = byMinor([
    { version: "0.5.2", items: [{ text: "c" }], published: "2026-03-03" },
    { version: "0.5.1", items: [{ text: "b" }], published: "2026-03-02" },
    { version: "0.5.0", items: [{ text: "a" }], published: "2026-03-01" },
    { version: "0.4.1", items: [{ text: "y" }], published: "2026-02-02" },
  ]);
  expect(out).toEqual([
    { version: "0.5.0", items: [{ text: "c" }, { text: "b" }, { text: "a" }], published: "2026-03-01", latest: "0.5.2" },
    { version: "0.4.0", items: [{ text: "y" }], published: "2026-02-02", latest: "0.4.1" },
  ]);
});
