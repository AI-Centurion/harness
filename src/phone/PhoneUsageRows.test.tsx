import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { hourText } from "../about/AccountUsageRows";
import { PhoneUsageRows, type PhoneUsage } from "./PhoneUsageRows";

const answer = vi.hoisted(() => ({ rows: [] as unknown[] }));
vi.mock("../transport", () => ({ poll: vi.fn(async () => answer.rows) }));

afterEach(cleanup);

const GIB = 1024 ** 3;
const RESETS_AT = Math.floor(Date.now() / 1000) + 5 * 3600 - 30;

test("each paired phone gets its name, a bar of the daily allowance, and when it resets", async () => {
  answer.rows = [{ name: "Pixel 10", bytes: GIB / 4, quota: GIB, resetsAt: RESETS_AT }] satisfies PhoneUsage[];
  render(<PhoneUsageRows />);
  const when = hourText(new Date(RESETS_AT * 1000));
  const cell = await screen.findByRole("group", { name: `Pixel 10: 268 MB of the relay's 1.1 GB daily allowance used (25%), resets ${when}` });
  expect(cell.getAttribute("title")).toBe(cell.getAttribute("aria-label"));
  expect((cell.querySelector(".account-usage-bar")!.firstChild as HTMLElement).style.width).toBe("25%");
  expect(cell.textContent).toBe(when);
  screen.getByText("Pixel 10");
});

test("nothing shows without a paired phone", async () => {
  answer.rows = [];
  const { container } = render(<PhoneUsageRows />);
  await Promise.resolve();
  expect(container.innerHTML).toBe("");
});
