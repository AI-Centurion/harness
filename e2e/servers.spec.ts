// The server list on a project's heading stays open for the click on a server and on its delete button. In WebKit, the
// Mac app's engine, a press does not focus the pressed button; src/project/ProjectRowServers.test.tsx checks that case.
import { expect, test } from "@playwright/test";
import { NOW } from "../src/mock/scenarios";
import { openSidebarDrawer } from "./openSidebarDrawer";

test("a server opens and its delete button deletes it without the list closing first", async ({ page, isMobile }) => {
  await page.clock.setFixedTime(NOW);
  await page.goto("?scenario=busy-queue");
  await page.waitForLoadState("networkidle");
  // A phone shows the sidebar as a drawer.
  if (isMobile) await openSidebarDrawer(page);
  await page.getByRole("button", { name: "3 servers of Harness" }).click();
  const list = page.getByRole("dialog", { name: "Servers of Harness" });
  await list.getByRole("button", { name: /^server-list-branch-titles/ }).click();
  await expect(list).toBeVisible();
  await list.getByRole("button", { name: "Delete docs-redesign" }).click();
  await expect(list.getByRole("button", { name: "Delete docs-redesign" })).toHaveCount(0);
  await expect(list).toBeVisible();
});
