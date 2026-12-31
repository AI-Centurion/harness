import { expect, it } from "vitest";

it("fails on purpose, to be reverted", () => {
  expect(1).toBe(2);
});
