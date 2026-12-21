import { expect, test } from "vitest";
import { servesRoom } from "./owner";

test("the shared relay serves every room", () => {
  expect(servesRoom(undefined, "a")).toBe(true);
  expect(servesRoom("", "a")).toBe(true);
});

test("an own relay serves only its owner's room", () => {
  expect(servesRoom("a", "a")).toBe(true);
  expect(servesRoom("a", "b")).toBe(false);
});
