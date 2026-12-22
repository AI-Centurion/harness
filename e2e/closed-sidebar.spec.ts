// A dialog the sidebar holds, opened while the sidebar is dragged closed.
import { expect, test } from "@playwright/test";

test("Settings opens by its shortcut over a closed sidebar", async ({ page, isMobile }) => {
  test.skip(isMobile, "the phone layout has no closed sidebar");
  await page.addInitScript(() => localStorage.setItem("sidebarWidth", "0"));
  await page.goto("?");
  await expect(page.locator(".app.sidebar-closed")).toBeVisible();
  const main = await page.locator("main.main").boundingBox();
  await page.keyboard.press("ControlOrMeta+,");
  await expect(page.getByRole("dialog")).toBeInViewport();
  // The closed sidebar still takes no room.
  expect(await page.locator("main.main").boundingBox()).toEqual(main);
  expect(main?.x).toBe(0);
});
