import { expect, test } from "vitest";
import { updatedAgo } from "./updatedAgo";

const NOW = Date.parse("2026-12-01T12:00:00Z");

test("says how long ago in the largest whole unit", () => {
  expect(updatedAgo("2026-12-01T10:00:00Z", NOW)).toBe("2 hours ago");
  expect(updatedAgo("2026-11-30T11:00:00Z", NOW)).toBe("yesterday");
  expect(updatedAgo("2026-11-20T12:00:00Z", NOW)).toBe("last week");
  expect(updatedAgo("2025-10-01T12:00:00Z", NOW)).toBe("last year");
});

test("a time under a minute ago, or in the future, is this minute", () => {
  expect(updatedAgo("2026-12-01T11:59:30Z", NOW)).toBe("this minute");
  expect(updatedAgo("2026-12-01T13:00:00Z", NOW)).toBe("this minute");
});

test("exactly one of a unit ago counts in that unit", () => {
  expect(updatedAgo("2026-12-01T11:00:00Z", NOW)).toBe("1 hour ago");
  expect(updatedAgo("2026-12-01T11:59:00Z", NOW)).toBe("1 minute ago");
});
