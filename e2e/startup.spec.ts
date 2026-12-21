// The start-up animation (src/startup/), which the other checks open the app without.
import { expect, test } from "@playwright/test";

test("the start-up animation covers the app, then leaves it", async ({ page }) => {
  await page.goto("?startup");
  await expect(page.locator(".startup")).toBeVisible();
  await expect(page.locator(".startup")).toHaveCount(0, { timeout: 10_000 });
  await expect(page.locator("#root > *").first()).toBeVisible();
  await page.reload();
  await expect(page.locator("#root > *").first()).toBeVisible();
  await expect(page.locator(".startup")).toHaveCount(0);
});
