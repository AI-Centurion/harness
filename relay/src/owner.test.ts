import { expect, test } from "vitest";
import { servesRoom } from "./owner";

test("the relay serves only its owner's room, and none without an owner", () => {
  expect(servesRoom("a", "a")).toBe(true);
  expect(servesRoom("a", "b")).toBe(false);
  expect(servesRoom(undefined, "a")).toBe(false);
  expect(servesRoom("", "a")).toBe(false);
});
