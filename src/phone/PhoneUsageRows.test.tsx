import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { PhoneUsageRows, resetsIn, type PhoneUsage } from "./PhoneUsageRows";

const answer = vi.hoisted(() => ({ rows: [] as unknown[] }));
vi.mock("../transport", () => ({ poll: vi.fn(async () => answer.rows) }));

afterEach(cleanup);

const GIB = 1024 ** 3;
const inFiveHours = () => Math.floor(Date.now() / 1000) + 5 * 3600 - 30;

test("each paired phone gets its name, a bar of the daily allowance, and when it resets", async () => {
  answer.rows = [{ name: "Pixel 10", bytes: GIB / 4, quota: GIB, resetsAt: inFiveHours() }] satisfies PhoneUsage[];
  render(<PhoneUsageRows />);
  const bar = await screen.findByRole("img", { name: /^Pixel 10: 268 MB of the relay's 1.1 GB daily allowance used \(25%\)$/ });
  expect(bar.getAttribute("title")).toBe(bar.getAttribute("aria-label"));
  expect((bar.firstChild as HTMLElement).style.width).toBe("25%");
  screen.getByText("Pixel 10");
  screen.getByText("resets in 5h (midnight UTC)");
});

test("nothing shows without a paired phone", async () => {
  answer.rows = [];
  const { container } = render(<PhoneUsageRows />);
  await Promise.resolve();
  expect(container.innerHTML).toBe("");
});

test("under an hour to go, the reset is in minutes", () => {
  expect(resetsIn(1000, 1000 * 1000 - 40 * 60_000)).toBe("40m");
  expect(resetsIn(1000, 1000 * 1000 + 5)).toBe("0m");
});
