import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

const NORMAL = ["Not now, I'm in the zone!", "I took a break, thank you!"];
const PUSHY = ["Don't sass me, robot!", "Fine! I'm going!"];

// handsOn reads localStorage when settings.tsx loads, so each test seeds it and imports the module afresh.
async function openBreakAlert(skips: number) {
  vi.resetModules();
  localStorage.clear();
  localStorage.setItem("breakSkips", String(skips));
  // 130 minutes of input, one per minute, ending now: a run past BREAK_AFTER.
  const now = Math.floor(Date.now() / 60_000);
  localStorage.setItem("handsOnMinutes", JSON.stringify(Array.from({ length: 130 }, (_, i) => now - 129 + i)));
  const { BreakAlert } = await import("./settings");
  render(<BreakAlert />);
  await act(async () => {});
}

beforeEach(() => {
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
    this.dispatchEvent(new Event("close"));
  };
});

const hasButtons = (names: string[]) => names.every((n) => screen.queryByRole("button", { hidden: true, name: n }));

test("the first break shows the normal text and buttons, with no photo", async () => {
  await openBreakAlert(0);
  expect(hasButtons(NORMAL)).toBeTruthy();
  expect(hasButtons(PUSHY)).toBeFalsy();
  expect(screen.queryByRole("img", { hidden: true })).toBeNull();
});

test("after one skip the dialog shows the photo, its caption and the two sassy buttons", async () => {
  await openBreakAlert(1);
  expect(screen.getByRole("img", { hidden: true }).getAttribute("alt")).toMatch(/cyclist/);
  expect(screen.getByText("Look at this person. Outside. Healthy. Could be you...")).toBeTruthy();
  expect(hasButtons(PUSHY)).toBeTruthy();
  expect(hasButtons(NORMAL)).toBeFalsy();
});

test("skipping adds one to the count kept in localStorage", async () => {
  await openBreakAlert(0);
  fireEvent.click(screen.getByRole("button", { hidden: true, name: NORMAL[0] }));
  expect(localStorage.getItem("breakSkips")).toBe("1");
});

test("skipping from the photo dialog adds another", async () => {
  await openBreakAlert(1);
  fireEvent.click(screen.getByRole("button", { hidden: true, name: PUSHY[0] }));
  expect(localStorage.getItem("breakSkips")).toBe("2");
});

test("taking a break sets the count back to 0", async () => {
  await openBreakAlert(2);
  fireEvent.click(screen.getByRole("button", { hidden: true, name: PUSHY[1] }));
  expect(localStorage.getItem("breakSkips")).toBe("0");
});

test("after a break the next dialog is the normal one again", async () => {
  await openBreakAlert(1);
  fireEvent.click(screen.getByRole("button", { hidden: true, name: PUSHY[1] }));
  cleanup();
  localStorage.removeItem("breakTaken"); // the next run of use is past BREAK_AFTER again
  vi.resetModules();
  const { BreakAlert } = await import("./settings");
  render(<BreakAlert />);
  await act(async () => {});
  expect(hasButtons(NORMAL)).toBeTruthy();
  expect(hasButtons(PUSHY)).toBeFalsy();
  expect(screen.queryByRole("img", { hidden: true })).toBeNull();
});
