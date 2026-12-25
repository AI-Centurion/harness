// Following someone in the shared chat on the mocked back end (src/mock/follow.ts), at both window sizes.
import { expect, test } from "@playwright/test";

test.beforeEach(({ page }) => page.emulateMedia({ reducedMotion: "reduce" }));

test("a follower gets the presenter's page under a bar that covers nothing, and clicks only draw", async ({ page }, { project }) => {
  await page.goto("?scenario=guest&follow=following");
  // On a phone the session is joined when the chat opens, and following shows the presenter's page in its place.
  if (project.name === "phone") await page.getByRole("button", { name: /^Collaborate/ }).click();
  const bar = page.locator(".follow-layer .follow-controls");
  await expect(bar).toContainText("You are following");
  await expect(page.locator(".person-cursor").first()).toBeVisible();

  const [barBox, appBox] = [await bar.boundingBox(), await page.locator(".main").boundingBox()];
  expect(barBox!.y + barBox!.height).toBeLessThanOrEqual(appBox!.y + 1);
  expect(barBox!.width).toBeLessThanOrEqual(page.viewportSize()!.width);
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);

  await page.mouse.click(appBox!.x + appBox!.width / 2, appBox!.y + appBox!.height / 2);
  await expect(page.locator(".drawn-mark")).toHaveCount(1);
  await bar.getByRole("button", { name: "Stop following" }).click();
  await expect(page.locator("html")).not.toHaveClass(/following/);
});

test("says so while the presenter is on something this person can't see", async ({ page }, { project }) => {
  await page.goto("?scenario=guest&follow=hidden");
  if (project.name === "phone") await page.getByRole("button", { name: /^Collaborate/ }).click();
  await expect(page.getByText("is on something you can't see.")).toBeVisible();
});
