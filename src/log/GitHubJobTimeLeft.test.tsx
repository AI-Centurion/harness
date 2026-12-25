import { act, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { GitHubJobTimeLeft, jobTimeLeft } from "./GitHubJobTimeLeft";

const NOW = Date.parse("2026-12-01T12:00:00Z");
beforeEach(() => vi.useFakeTimers({ now: NOW }));
afterEach(() => vi.useRealTimers());

test("hours and minutes, minutes alone in the last hour, never below zero", () => {
  expect(jobTimeLeft(312.9)).toBe("5 h 12 min left");
  expect(jobTimeLeft(60)).toBe("1 h 0 min left");
  expect(jobTimeLeft(42.5)).toBe("42 min left");
  expect(jobTimeLeft(-3)).toBe("0 min left");
});

test("counts down on the clock and turns to the warning colour in the last half hour", () => {
  render(<GitHubJobTimeLeft endsAt={NOW / 1000 + 31 * 60} />);
  const shown = screen.getByText("31 min left");
  expect(shown.classList).not.toContain("warn");
  act(() => void vi.advanceTimersByTime(60_000));
  expect(shown.textContent).toBe("30 min left");
  act(() => void vi.advanceTimersByTime(1_000));
  expect(shown.textContent).toBe("29 min left");
  expect(shown.classList).toContain("warn");
});
