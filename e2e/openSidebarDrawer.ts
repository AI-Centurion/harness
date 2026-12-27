import { type Page } from "@playwright/test";
import { withinWidth } from "./withinWidth";

// Opens the phone's sidebar and waits for it to finish sliding in: a click before then is retried, and each retry
// scrolls the list, which closes an open menu.
export async function openSidebarDrawer(page: Page) {
  await page.locator(".nav-open-button").click();
  await withinWidth(page, page.locator("#nav"));
}
