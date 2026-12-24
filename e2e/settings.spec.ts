// The settings of the app and of a project: every page fits its window without clipped text, on the desktop and the phone.
import { expect, type Page, test } from "@playwright/test";
import { NOW } from "../src/mock/scenarios";

const APP_PAGES = ["General", "Limits", "Remote work", "Accounts", "Personas", "Slack", "Jira", "Backups"];
const PROJECT_PAGES = ["Instructions", "Accounts", "Pull requests"];

async function open(page: Page, isMobile: boolean) {
  await page.clock.setFixedTime(NOW);
  await page.goto("?scenario=busy-queue");
  await page.waitForLoadState("networkidle");
  if (isMobile) await page.locator(".nav-open-button").click();
}

// Elements of the settings window whose content is wider than they are.
const tooWide = (page: Page) =>
  page.locator("dialog").evaluate((dialog) =>
    [...dialog.querySelectorAll<HTMLElement>("*")]
      .filter((e) => e.checkVisibility() && !e.closest(".sr-only, svg") && e.scrollWidth > e.clientWidth + 1)
      .filter((e) => getComputedStyle(e).display !== "inline" && getComputedStyle(e).textOverflow !== "ellipsis")
      .map((e) => `${e.tagName.toLowerCase()}.${e.className}: ${e.scrollWidth} > ${e.clientWidth}`),
  );

async function checkPages(page: Page, isMobile: boolean, names: string[], kind: string) {
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByRole("tab")).toHaveCount(names.length);
  if (isMobile) await expect(page).toHaveScreenshot(`${kind}-settings.png`);
  for (const name of names) {
    await dialog.getByRole("tab", { name }).click();
    await expect(dialog.getByRole("heading", { name, level: 3 })).toBeVisible();
    expect(await tooWide(page), name).toEqual([]);
    await expect(page).toHaveScreenshot(`${kind}-settings-${name.toLowerCase().replaceAll(" ", "-")}.png`);
    if (isMobile) await dialog.getByRole("button", { name: "Settings", exact: true }).click();
  }
}

test("every page of the app's settings fits", async ({ page, isMobile }) => {
  await open(page, isMobile);
  await page.locator(".settings-open").click();
  await checkPages(page, isMobile, APP_PAGES, "app");
});

test("every page of a project's settings fits", async ({ page, isMobile }) => {
  await open(page, isMobile);
  await page.locator("#nav .row-main .name").filter({ visible: true }).first().click({ button: "right" });
  await page.getByText("Project settings…").filter({ visible: true }).click();
  await checkPages(page, isMobile, PROJECT_PAGES, "project");
});
