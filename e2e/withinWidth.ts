import { expect, type Locator, type Page } from "@playwright/test";

// Each of `items` is shown and lies across the viewport's width, not past its left or right edge.
export async function withinWidth(page: Page, items: Locator) {
  const width = page.viewportSize()!.width;
  expect(await items.count()).toBeGreaterThan(0);
  for (const item of await items.all()) {
    await expect(item).toBeVisible();
    // Polled, since a drawer may still be sliding in from the left (the sidebar) or the right (the queue); a pixel
    // of slack for sub-pixel positions.
    await expect.poll(async () => (await item.boundingBox())!.x).toBeGreaterThanOrEqual(-1);
    await expect.poll(async () => ((b) => b.x + b.width)((await item.boundingBox())!)).toBeLessThanOrEqual(width + 1);
  }
}
