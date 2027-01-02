// Screenshots and layout checks of the UI on the mocked back end (mock.html), for each scenario, at the desktop and
// phone sizes of playwright.config.ts. The screenshots are taken on GitHub's Linux runners and compared only on Linux:
// after an intended change, `harness-command run-on-github "npm run e2e:update"` writes them again and pushes them to
// the branch.
import { expect, type Locator, type Page, test } from "@playwright/test";
import { NOW, SCENARIOS } from "../src/mock/scenarios";
import { clipped } from "./clipped";
import { openSidebarDrawer } from "./openSidebarDrawer";
import { withinWidth } from "./withinWidth";

// The panes that must never scroll sideways, and those whose rows must not clip their text.
const PANES = ["html", "body", "#nav", "#queue", "main.main"];
const ROW_PANES = ["#nav", "#queue", "#chat"];
// The names of busy-queue's projects that are not archived: the archived group starts shut. Its open chat tab, Queue
// jump, has one project in its context, so the sidebar lists that one until the chat is folded.
const projectNames = (page: Page) => page.locator("#nav .row-main .name").filter({ visible: true });
const UNARCHIVED_PROJECTS = 3;
const QUEUE_JUMP_PROJECTS = 1;

async function open(page: Page, scenario: string) {
  // Fixed, so ages ("5 min ago") and the hour bar match the screenshots.
  await page.clock.setFixedTime(NOW);
  await page.goto(`?scenario=${scenario}`);
  await expect(page.locator("#root > *").first()).toBeVisible();
  // The first polls have answered: the sidebar shows its projects, or the empty sidebar has settled.
  await page.waitForLoadState("networkidle");
}

// The visible panes among `selectors` whose content is wider than the pane: they scroll sideways.
const wide = (page: Page, selectors: string[]) =>
  page.evaluate(
    (selectors) =>
      selectors.flatMap((s) =>
        [...document.querySelectorAll<HTMLElement>(s)]
          .filter((e) => e.checkVisibility() && e.scrollWidth > e.clientWidth)
          .map((e) => `${s}: ${e.scrollWidth} > ${e.clientWidth}`),
      ),
    selectors,
  );

// The lines the open project's Work heading takes: the distinct rounded middles of its parts (its icon,
// its words, the grouping dropdown). One when they all sit on one line.
const prHeadingLines = (page: Page) =>
  page
    .locator(".slide[data-open=true] h3")
    .filter({ has: page.locator(".pr-grouping") })
    .evaluate((heading) => {
      const middles = [...heading.children].map((part) => {
        const box = part.getBoundingClientRect();
        return Math.round(box.top + box.height / 2);
      });
      return [...new Set(middles)];
    });

async function checkLayout(page: Page) {
  expect(await wide(page, PANES)).toEqual([]);
  expect(await clipped(page, ROW_PANES)).toEqual([]);
}

for (const scenario of SCENARIOS) {
  test(`${scenario} looks as it did`, async ({ page }) => {
    await open(page, scenario);
    await expect(page).toHaveScreenshot(`${scenario}.png`, { fullPage: true });
  });

  test(`${scenario} has no sideways scrolling or clipped text`, async ({ page }) => {
    await open(page, scenario);
    await checkLayout(page);
  });
}

test("busy-queue's Work group shows a pull request's agent and the agent's working tree under it", async ({ page }) => {
  await open(page, "busy-queue");
  if (await page.locator(".nav-open-button").isVisible()) await openSidebarDrawer(page);
  const nav = page.locator("#nav");
  await nav.getByRole("button", { name: "Show the agents on #42" }).click();
  await nav.locator(".pr-agents").getByRole("button", { name: /^Show the working tree of/ }).click();
  await withinWidth(page, nav.locator(".pr-agents .agent-row, .pr-agents .item.tree").filter({ visible: true }));
  await checkLayout(page);
  await expect(nav).toHaveScreenshot("busy-queue-work.png");
});

for (const grouping of ["files", "repo", "branch", "next", "none"]) {
  test(`many-pull-requests' Work group grouped by ${grouping}`, async ({ page }) => {
    await open(page, "many-pull-requests");
    if (await page.locator(".nav-open-button").isVisible()) await openSidebarDrawer(page);
    const nav = page.locator("#nav");
    // The folded projects have the same list, hidden.
    const openProject = nav.locator(".slide[data-open=true]").filter({ has: page.locator(".pr-grouping") });
    await openProject.locator(".pr-grouping").selectOption(grouping);
    await withinWidth(page, openProject.locator(".pr-name-end, .pr-number"));
    await checkLayout(page);
    await expect(nav).toHaveScreenshot(`many-pull-requests-${grouping}.png`);
  });
}

test("the About dialog links a fork contributor's GitHub profile on their change's row", async ({ page }) => {
  await open(page, "busy-queue");
  if (await page.locator(".nav-open-button").isVisible()) await page.locator(".nav-open-button").click();
  await page.getByRole("button", { name: "About Harness 0.0.0-mock" }).click();
  const dialog = page.getByRole("dialog");
  const contributor = dialog.getByRole("link", { name: "by @octo-contributor" });
  await expect(contributor).toHaveAttribute("href", "https://github.com/octo-contributor");
  await withinWidth(page, dialog.locator(".whats-new-item"));
  expect(await clipped(page, ["dialog"])).toEqual([]);
  await expect(dialog).toHaveScreenshot("about-contributor.png");
});

// `button` sits on one row with the item's other list of runs and, on the desktop, with Timestamps and Trail too;
// the phone moves those two to the next row when there are two lists.
async function expectOneRow(page: Page, button: Locator) {
  const middle = async (item: Locator) => ((b) => Math.round(b.y + b.height / 2))((await item.boundingBox())!);
  const toggles = test.info().project.name === "desktop" ? await page.locator(".log-toggles label").all() : [];
  for (const other of [...(await page.locator(".runs-dropdown-button").all()), ...toggles]) {
    expect(Math.abs((await middle(button)) - (await middle(other)))).toBeLessThanOrEqual(1);
  }
}

test("busy-queue's agent lists its runs on GitHub beside the toggles, and a failed run opens on its log", async ({ page }) => {
  await open(page, "busy-queue");
  if (await page.locator(".nav-open-button").isVisible()) await page.locator(".nav-open-button").click();
  await page.locator("#nav").getByRole("button", { name: /dark-mode-toggle/ }).filter({ visible: true }).first().click();
  const button = page.getByRole("button", { name: "1 running on GitHub" });
  await expectOneRow(page, button);
  await button.click();
  const panel = page.getByRole("dialog", { name: "Runs on GitHub" });
  await panel.getByRole("button", { name: "failed npm test" }).click();
  await expect(panel.getByText("Process completed with exit code 1.")).toBeVisible();
  await withinWidth(page, panel);
  await checkLayout(page);
  expect(await clipped(page, [".runs-dropdown-panel"])).toEqual([]);
  await expect(panel).toHaveScreenshot("busy-queue-github-runs.png");
});

test("busy-queue's agent lists its commands running in the background beside its runs on GitHub, and one opens on its output", async ({ page }) => {
  await open(page, "busy-queue");
  if (await page.locator(".nav-open-button").isVisible()) await page.locator(".nav-open-button").click();
  await page.locator("#nav").getByRole("button", { name: /dark-mode-toggle/ }).filter({ visible: true }).first().click();
  const button = page.getByRole("button", { name: "1 running in the background" });
  await expectOneRow(page, button);
  await withinWidth(page, page.locator(".log-toggles > *"));
  await button.click();
  const panel = page.getByRole("dialog", { name: "Running in the background" });
  await panel.getByRole("button", { name: /Wait for the pull request's checks to finish/ }).click();
  await expect(panel.getByText("e2e: queued")).toBeVisible();
  await withinWidth(page, panel);
  await checkLayout(page);
  expect(await clipped(page, [".runs-dropdown-panel"])).toEqual([]);
  await expect(panel).toHaveScreenshot("busy-queue-background-commands.png");
});

test("busy-queue's conversation lists the server it runs in the background, with no runs on GitHub", async ({ page }) => {
  await open(page, "busy-queue");
  if (await page.locator(".nav-open-button").isVisible()) await page.locator(".nav-open-button").click();
  await page.locator("#nav").getByRole("button", { name: /Talking about the queue's design/ }).filter({ visible: true }).first().click();
  await page.getByRole("button", { name: "1 running in the background" }).click();
  await expect(page.getByRole("dialog", { name: "Running in the background" }).getByText("npm run mock -- --port 1430 --strictPort")).toBeVisible();
  await expect(page.locator(".log-toggles").getByRole("button", { name: /on GitHub/ })).toHaveCount(0);
  expect(await clipped(page, [".runs-dropdown-panel"])).toEqual([]);
});

// The controls that change Harness, none of which someone invited to read it may see.
const CHANGING = [".new", ".meta-open", ".more", ".add", ".settings-open", ".pair-open", ".ask-open", ".quality-switch", ".bar-new", ".bar-talk", ".ask-menu-button", ".queue-new", ".queue-head .queue-brief", ".queue-actions", ".brief-actions", ".log-send textarea", ".chat-end"];

test("guest sees the read-only banner and none of the controls that change Harness", async ({ page }) => {
  await open(page, "guest");
  await expect(page.locator(".read-only-banner")).toBeInViewport();
  for (const s of CHANGING) await expect(page.locator(s).filter({ visible: true }), s).toHaveCount(0);
});

test("guest has no sidebar, and the chat tabs are only the guest's chats", async ({ page }) => {
  await open(page, "guest");
  await expect(page.locator("#nav")).toHaveCount(0);
  await page.getByRole("button", { name: /^Collaborate/ }).first().click();
  await expect(page.locator("#chat").getByRole("tab")).toHaveText(["Queue jump", "Billing launch"]);
});

// The + on the heading of the sidebar's Jira group.
const jiraProjectButton = (page: Page) => page.locator("#nav").getByRole("button", { name: "Add a Jira project" });
const openIssueFilters = async (page: Page) => {
  await page.locator("#nav").getByRole("button", { name: /^Filter the issues of Mobile apps/ }).click();
  return page.getByRole("dialog", { name: /^Filter the issues of Mobile apps/ });
};
// Opens chat `name`, whose tab does not fit on the Collaborate row, from the more-chats dropdown at the row's end.
const pickFromMoreChats = async (page: Page, name: string) => {
  const chat = page.locator("#chat");
  await chat.getByRole("button", { name: /^\d+ more chats?/ }).click();
  await chat.getByRole("list", { name: "More chats" }).locator(".chat-tab-row-pick", { hasText: name }).click();
};
const openJiraSettings = async (page: Page) => {
  await page.locator("#nav").getByRole("button", { name: "Settings" }).click();
  await page.getByRole("dialog").getByRole("tab", { name: "Jira" }).click();
};

test.describe("desktop", () => {
  test.skip(({ isMobile }) => isMobile, "the sidebar and queue are drawers on a phone");

  test("busy-queue shows the projects, queue sections and pull request status in view", async ({ page }) => {
    await open(page, "busy-queue");
    await expect(projectNames(page)).toHaveCount(QUEUE_JUMP_PROJECTS);
    await page.locator("#chat .chat-head h2 button").click();
    await expect(projectNames(page)).toHaveCount(UNARCHIVED_PROJECTS);
    await withinWidth(page, projectNames(page));
    await withinWidth(page, page.locator("#queue .queue-section"));
    await expect(page.locator("#queue .queue-section").first()).toBeInViewport();
    await withinWidth(page, page.locator("#nav .item.pr .spinner"));
    await expect(page.locator("#nav .item.pr .spinner").first()).toBeInViewport();
  });

  test("busy-queue's Jira issues list in the sidebar, Show all adds the others with Load more, and one opens beside them", async ({ page }) => {
    await open(page, "busy-queue");
    const issues = page.locator("#nav .jira-issues");
    await issues.getByRole("button", { name: "Show all" }).first().click();
    await expect(issues.getByRole("button", { name: "Load more of the other issues in Web" })).toHaveCount(1);
    await issues.getByRole("button", { name: "Show fewer" }).click();
    await issues.getByRole("button", { name: /^WEB-91/ }).click();
    const pane = page.locator("main.main");
    await expect(pane.getByRole("heading", { name: /^WEB-91/, level: 2 })).toBeVisible();
    await expect(pane.getByRole("button", { name: /Bo Chen/ })).toBeVisible();
    await checkLayout(page);
    await expect(page).toHaveScreenshot("busy-queue-jira-issue.png");
  });

  test("busy-queue's tickets open their linked GitHub and Jira issues", async ({ page }) => {
    await open(page, "busy-queue");
    const links = page.locator("#queue .queue-links");
    await links.getByRole("button", { name: "Jira" }).click();
    await expect(page.locator("main.main").getByRole("heading", { name: /^WEB-12/, level: 2 })).toBeVisible();
    await links.getByRole("button", { name: "GitHub" }).click();
    await expect(page.locator("main.main").getByRole("heading", { name: /^#48/, level: 2 })).toBeVisible();
    await checkLayout(page);
  });

  test("busy-queue's + on Jira lists the Jira projects not added yet", async ({ page }) => {
    await open(page, "busy-queue");
    await jiraProjectButton(page).click();
    const dialog = page.getByRole("dialog", { name: "Add a Jira project" });
    await expect(dialog.getByRole("button", { name: "Operations (OPS)" })).toBeVisible();
    const box = (await dialog.boundingBox())!;
    expect(Math.abs(box.x + box.width / 2 - page.viewportSize()!.width / 2)).toBeLessThanOrEqual(1);
    expect(await clipped(page, ["dialog"])).toEqual([]);
    await expect(page).toHaveScreenshot("busy-queue-add-jira-project.png");
    await dialog.getByRole("button", { name: "Operations (OPS)" }).click();
    const addButton = page.getByRole("dialog", { name: "Add Operations" }).getByRole("button", { name: "Add" });
    await expect(addButton).toBeFocused();
    expect(await clipped(page, ["dialog"])).toEqual([]);
    await page.keyboard.press("Enter");
    await expect(page.locator("#nav .jira-issues").getByText("Operations", { exact: true })).toBeVisible();
    await expect(page.getByRole("dialog")).toHaveCount(0);
  });

  test("busy-queue's filtered Jira project shows its filters on one line and edits them", async ({ page }) => {
    await open(page, "busy-queue");
    await expect(page.locator("#nav").getByTitle(/^Epic: MOB-9 .* JQL: /)).toBeVisible();
    const dialog = await openIssueFilters(page);
    await dialog.getByLabel("JQL query").fill("(priority = High");
    await dialog.getByRole("button", { name: "Save" }).click();
    await expect(dialog.getByRole("alert")).toBeVisible();
    await expect(dialog.getByLabel("JQL query")).toHaveValue("(priority = High");
    expect(await clipped(page, ["dialog"])).toEqual([]);
    await expect(page).toHaveScreenshot("busy-queue-jira-filters.png");
  });

  test("Settings connects Jira, once checked on the Connections page, and shows who is connected", async ({ page }) => {
    await open(page, "empty");
    await page.locator("#nav").getByRole("button", { name: "Settings" }).click();
    const dialog = page.getByRole("dialog");
    await dialog.getByRole("tab", { name: "Connections" }).click();
    await dialog.getByRole("checkbox", { name: "Jira" }).check();
    await dialog.getByRole("tab", { name: "Jira" }).click();
    await expect(dialog.getByLabel("Site")).toBeVisible();
    expect(await clipped(page, ["dialog"])).toEqual([]);
    await expect(page).toHaveScreenshot("empty-jira-settings.png");
    await dialog.getByLabel("Site").fill("acme.atlassian.net");
    await dialog.getByLabel("Email").fill("sam@acme.example");
    await dialog.getByRole("textbox", { name: "API token" }).fill("token");
    await dialog.getByRole("button", { name: "Connect" }).click();
    await expect(dialog.getByRole("button", { name: "Disconnect" })).toBeVisible();
    await expect(page).toHaveScreenshot("empty-jira-connected.png");
  });

  test("busy-queue's activity graph opens every project's metrics, which a project picked narrows, and Close shuts", async ({ page }) => {
    await open(page, "busy-queue");
    await page.locator("#nav .hands-on").click();
    const pane = page.locator("main.main .metrics");
    await expect(pane.getByRole("heading", { name: "Metrics", exact: true })).toBeVisible();
    await expect(pane.locator(".metrics-card svg")).toHaveCount(4);
    await expect(page).toHaveScreenshot("busy-queue-global-metrics.png");
    await expect(pane.locator(".metrics-card").last()).toHaveScreenshot("busy-queue-global-metrics-prompts.png");
    await checkLayout(page);
    await pane.getByRole("combobox", { name: "Project" }).selectOption({ label: "Harness" });
    await expect(pane.locator(".metrics-card svg")).toHaveCount(4);
    await pane.getByRole("button", { name: "Close" }).click();
    await expect(pane).toHaveCount(0);
  });

  test("busy-queue's Work heading fits on one line", async ({ page }) => {
    await open(page, "busy-queue");
    expect(await prHeadingLines(page)).toHaveLength(1);
  });

  test("busy-queue's folded chat is as tall as the queue's Archive bar", async ({ page }) => {
    await open(page, "busy-queue");
    await page.locator("#chat .chat-head h2 button").click();
    await expect(page.locator("#chat")).toHaveAttribute("data-open", "false");
    const heading = (await page.locator("#queue .queue-archive h3").boundingBox())!;
    // Polled while the body finishes folding; the chat's top border is one more pixel.
    await expect.poll(async () => (await page.locator("#chat").boundingBox())!.height - 1).toBeCloseTo(heading.height, 0);
  });

  test("busy-queue's section bars, In progress's with its limit select, are all one height, and Archive's is the folded chat's", async ({ page }) => {
    await open(page, "busy-queue");
    await page.locator("#chat .chat-head h2 button").click();
    await expect(page.locator("#chat")).toHaveAttribute("data-open", "false");
    await expect(page.locator("#queue .queue-heading-working select")).toBeVisible();
    const bars = page.locator("#queue .queue-section:not(.queue-archive) > h3, #queue .queue-section:not(.queue-archive) > .queue-section-head");
    const archiveBar = (await page.locator("#queue .queue-archive h3").boundingBox())!.height;
    expect(await bars.count()).toBeGreaterThan(3);
    const heights = await bars.evaluateAll((es) => es.map((e) => e.getBoundingClientRect().height));
    expect(new Set(heights)).toEqual(new Set([heights[0]]));
    // Polled while the chat's body finishes folding; its top border is one more pixel.
    await expect.poll(async () => (await page.locator("#chat").boundingBox())!.height - 1).toBe(archiveBar);
  });

  test("busy-queue's closed Archive bar stays on Collaborate while the tickets scroll", async ({ page }) => {
    await open(page, "busy-queue");
    const gapAt = (end: "top" | "bottom") =>
      page.evaluate((at) => {
        const tickets = document.querySelector("#queue .queue-tickets")!;
        tickets.scrollTo(0, at === "top" ? 0 : tickets.scrollHeight);
        return document.getElementById("chat")!.getBoundingClientRect().top - document.querySelector("#queue .queue-archive")!.getBoundingClientRect().bottom;
      }, end);
    await expect.poll(() => gapAt("top")).toBe(0);
    await expect.poll(() => gapAt("bottom")).toBe(0);
    await page.locator("#chat .chat-head h2 button").click();
    await expect.poll(() => gapAt("top")).toBe(0);
    // Taller than its tickets: the spare space goes above Archive, not below it.
    await page.setViewportSize({ width: 1440, height: 3000 });
    await expect.poll(() => gapAt("top")).toBe(0);
    await expect.poll(() => page.locator("#queue .queue-tickets").evaluate((t) => t.scrollHeight - t.clientHeight)).toBe(0);
  });

  test("busy-queue's tickets all show Ticket, Agent and PR, in Archive too", async ({ page }) => {
    await open(page, "busy-queue");
    const expectLinksOn = async (tickets: Locator) => {
      await expect(tickets.first()).toBeVisible();
      const count = await tickets.count();
      for (const label of [/^Ticket$/, /^Agent$/, /^PR/])
        await expect(tickets.locator(".queue-links .queue-brief").filter({ hasText: label, visible: true })).toHaveCount(count);
    };
    await expectLinksOn(page.locator("#queue .queue-tickets .queue-item"));
    await page.locator("#queue .queue-archive h3 button").click();
    await expectLinksOn(page.locator("#queue .queue-archive .queue-item"));
  });

  test("busy-queue's open Archive leaves only the Queue row above it, which brings the tickets back", async ({ page }) => {
    await open(page, "busy-queue");
    await page.locator("#queue .queue-archive h3 button").click();
    const reopen = page.locator("#queue .queue-reopen");
    const gap = async () => (await page.locator("#queue .queue-archive").boundingBox())!.y - (await reopen.boundingBox())!.y - (await reopen.boundingBox())!.height;
    await expect.poll(gap).toBeCloseTo(0, 0);
    await reopen.getByRole("button", { name: "Queue" }).click();
    await expect(reopen).toHaveCount(0);
    await expect.poll(() => page.locator("#queue .queue-tickets").evaluate((t) => t.clientHeight)).toBeGreaterThan(200);
  });

  test("a sidebar dragged closed is gone at 730px, and the top bar's button opens it again", async ({ page }) => {
    await page.addInitScript(() => localStorage.setItem("sidebarWidth", "0"));
    await page.setViewportSize({ width: 730, height: 900 });
    await open(page, "busy-queue");
    await expect(page.locator("#nav")).toBeHidden();
    await expect(page.locator(".main-bar > .queue-open-button")).toBeVisible();
    await page.getByRole("button", { name: "Show sidebar" }).click();
    await expect(page.locator("#nav")).toBeVisible();
  });

  test("empty says no project is selected", async ({ page }) => {
    await open(page, "empty");
    await expect(page.getByText("No project selected.")).toBeInViewport();
  });

  test("offline says what could not be loaded", async ({ page }) => {
    await open(page, "offline");
    await expect(page.getByText(/back end is not answering/).first()).toBeInViewport();
  });

  test("busy-queue's chat projects open from the tab's context button, ticked as they are", async ({ page }) => {
    await open(page, "busy-queue");
    await page.locator("#chat").getByRole("button", { name: "Chat context: Harness" }).click();
    const dialog = page.getByRole("dialog", { name: "Projects in Queue jump" });
    await expect(dialog).toBeInViewport();
    await expect(dialog.getByRole("checkbox", { name: "Harness" })).toBeChecked();
    expect(await clipped(page, ["dialog"])).toEqual([]);
    await expect(page).toHaveScreenshot("busy-queue-chat-projects.png");
  });

  test("busy-queue's chat ends after a confirmation, and its tab goes", async ({ page }) => {
    await open(page, "busy-queue");
    const chat = page.locator("#chat");
    await chat.getByRole("button", { name: "End Queue jump" }).click();
    const dialog = page.getByRole("dialog", { name: "End Queue jump?" });
    await expect(dialog).toBeInViewport();
    expect(await clipped(page, ["dialog"])).toEqual([]);
    await expect(page).toHaveScreenshot("busy-queue-end-chat.png");
    await dialog.getByRole("button", { name: "End chat" }).click();
    await expect(dialog).toHaveCount(0);
    await expect(chat.getByRole("tab")).toHaveText(["billing", "ann", "launch", "Billing launch"]);
    await chat.getByRole("button", { name: "6 more chats, some unread" }).click();
    await expect(chat.getByRole("list", { name: "More chats" }).getByRole("listitem")).toHaveText([
      "design0×",
      "WEB-91 Checkout button hidden behind the keyboard on small phones×",
      "#57 Sidebar flickers when a pull request merges×",
      "#63 Keep the pull request list while it refreshes×",
      "Site copy1×",
      "Weekly reviewAll×",
    ]);
    await page.keyboard.press("Escape");
    await checkLayout(page);
    await expect(page).toHaveScreenshot("busy-queue-chat-ended.png");
  });

  test("busy-queue's Slack conversation opens from the sidebar's Slack row with its image, the sign-in notice and the reply box, narrows the sidebar, and shows a forwarded message as a card", async ({ page }) => {
    await open(page, "busy-queue");
    await page.getByRole("navigation", { name: "Slack" }).getByRole("button", { name: /^Slack (view|filtered)/ }).click();
    const chat = page.locator("#chat");
    await expect(chat.getByRole("tab", { name: /billing/ })).toHaveAttribute("aria-selected", "true");
    await expect(chat.getByRole("link", { name: "Open in Slack" })).toBeInViewport();
    await expect(chat.getByText(/Replies go to|Projects: Billing API/)).toHaveCount(0);
    await expect(chat.getByRole("textbox", { name: "Message" })).toHaveCount(0);
    await expect(chat.getByRole("textbox", { name: "Reply" })).toBeVisible();
    await expect(chat.getByRole("button", { name: "Sign in again" })).toBeVisible();
    await expect(chat.getByRole("img", { name: "invoices-per-hour.png" })).toBeVisible();
    await expect(page.getByRole("navigation", { name: "Slack" }).getByRole("button", { name: "Slack filtered by chat context" })).toBeVisible();
    await expect(chat.getByRole("button", { name: "Chat context: Billing API" })).toBeVisible();
    await checkLayout(page);
    await expect(page).toHaveScreenshot("busy-queue-slack.png");
    await chat.getByRole("tab", { name: /^ann/ }).click();
    const forwarded = chat.getByRole("blockquote", { name: "Forwarded message from Bob Ray" });
    await expect(forwarded).toBeInViewport();
    await expect(forwarded.getByText("Thread in #launch")).toBeVisible();
    await checkLayout(page);
  });

  test("busy-queue's chat lists its people from the tab's person button, each invited one with Remove", async ({ page }) => {
    await open(page, "busy-queue");
    await pickFromMoreChats(page, "Billing launch");
    await page.locator("#chat").getByRole("button", { name: "People in Billing launch: 5" }).click();
    const dialog = page.getByRole("dialog", { name: "People in Billing launch" });
    await expect(dialog).toBeInViewport();
    await expect(dialog.getByRole("button", { name: /^Remove / })).toHaveCount(3);
    expect(await clipped(page, ["dialog"])).toEqual([]);
    await expect(page).toHaveScreenshot("busy-queue-chat-people.png");
  });

  test("busy-queue's Invite dialog makes a one-time link from the people dialog", async ({ page }) => {
    await open(page, "busy-queue");
    await pickFromMoreChats(page, "Billing launch");
    await page.locator("#chat").getByRole("button", { name: "People in Billing launch: 5" }).click();
    await page.getByRole("button", { name: "Add people" }).click();
    const dialog = page.getByRole("dialog", { name: "Invite people to Billing launch" });
    await dialog.getByRole("button", { name: "Create invite link" }).click();
    await expect(dialog.getByRole("button", { name: "Create another invite link" })).toBeVisible();
    await expect(dialog).toBeInViewport();
    expect(await clipped(page, ["dialog"])).toEqual([]);
    await expect(page).toHaveScreenshot("busy-queue-invite.png");
  });

  test("busy-queue's Pair phone opens from the sidebar with a pairing link and the paired devices", async ({ page }) => {
    await open(page, "busy-queue");
    await page.getByRole("button", { name: "Pair phone" }).click();
    const dialog = page.getByRole("dialog", { name: "Pair phone" });
    await expect(dialog.getByText("Will's iPhone")).toBeVisible();
    await expect(dialog).toBeInViewport();
    expect(await clipped(page, ["dialog"])).toEqual([]);
    await expect(page).toHaveScreenshot("busy-queue-pair-phone.png");
  });
});

test.describe("phone", () => {
  test.skip(({ isMobile }) => !isMobile, "only a phone shows the sidebar and queue as drawers");

  test("busy-queue's sidebar drawer shows the projects in view", async ({ page }) => {
    await open(page, "busy-queue");
    await page.locator(".nav-open-button").click();
    await expect(projectNames(page)).toHaveCount(UNARCHIVED_PROJECTS);
    await withinWidth(page, projectNames(page));
    await checkLayout(page);
    await expect(page).toHaveScreenshot("busy-queue-sidebar.png", { fullPage: true });
  });

  test("busy-queue's Work heading fits on one line in the sidebar drawer", async ({ page }) => {
    await open(page, "busy-queue");
    await page.locator(".nav-open-button").click();
    expect(await prHeadingLines(page)).toHaveLength(1);
  });

  test("busy-queue's Jira issue opens from the sidebar drawer and fits", async ({ page }) => {
    await open(page, "busy-queue");
    await openSidebarDrawer(page);
    await page.locator("#nav .jira-issues").getByRole("button", { name: /^WEB-91/ }).click();
    await expect(page.locator("main.main").getByRole("heading", { name: /^WEB-91/, level: 2 })).toBeInViewport();
    await checkLayout(page);
    await expect(page).toHaveScreenshot("busy-queue-jira-issue.png");
  });

  test("busy-queue's Jira filters fit", async ({ page }) => {
    await open(page, "busy-queue");
    await openSidebarDrawer(page);
    const dialog = await openIssueFilters(page);
    await expect(dialog.getByLabel("Epic")).toHaveValue("MOB-9");
    await withinWidth(page, dialog.getByRole("button"));
    expect(await clipped(page, ["dialog"])).toEqual([]);
    await expect(page).toHaveScreenshot("busy-queue-jira-filters.png");
  });

  test("Settings' Jira page fits", async ({ page }) => {
    await open(page, "busy-queue");
    await openSidebarDrawer(page);
    await openJiraSettings(page);
    await expect(page.getByRole("dialog").getByText("acme.atlassian.net")).toBeVisible();
    expect(await clipped(page, ["dialog"])).toEqual([]);
    await expect(page).toHaveScreenshot("busy-queue-jira-settings.png");
  });

  test("busy-queue's queue drawer shows the queue sections in view", async ({ page }) => {
    await open(page, "busy-queue");
    await page.getByRole("button", { name: "Queue of Harness" }).click();
    await withinWidth(page, page.locator("#queue .queue-section"));
    await checkLayout(page);
    await expect(page).toHaveScreenshot("busy-queue-queue.png", { fullPage: true });
  });

  test("busy-queue's chat drawer has the tab's end button in view, and its dialog fits", async ({ page }) => {
    await open(page, "busy-queue");
    await page.getByRole("button", { name: /^Collaborate/ }).click();
    const chat = page.locator("#chat");
    const end = chat.getByRole("button", { name: "End Queue jump" });
    await expect(end).toBeVisible();
    await withinWidth(page, end);
    await checkLayout(page);
    await end.click();
    const dialog = page.getByRole("dialog", { name: "End Queue jump?" });
    await withinWidth(page, dialog.getByRole("button"));
    expect(await clipped(page, ["dialog"])).toEqual([]);
    await expect(page).toHaveScreenshot("busy-queue-end-chat.png");
  });

  test("guest's chat drawer opens from the top bar, and a link out of it leaves Back to chat", async ({ page }) => {
    await open(page, "guest");
    await page.getByRole("button", { name: /^Collaborate, \d+ unread conversations?$/ }).click();
    await withinWidth(page, page.locator("#chat .chat-line"));
    await checkLayout(page);
    await expect(page).toHaveScreenshot("guest-chat.png", { fullPage: true });
    await page.locator("#chat").getByRole("link", { name: "T103" }).click();
    await expect(page.locator("#chat")).toHaveCount(0);
    await expect(page.getByRole("button", { name: "‹ Back to chat" })).toBeInViewport();
    await expect(page).toHaveScreenshot("guest-chat-link.png", { fullPage: true });
    await page.getByRole("button", { name: "‹ Back to chat" }).click();
    await expect(page.locator("#chat")).toBeVisible();
  });

  test("the project switcher's input stays put while the list of matches shrinks to none", async ({ page }) => {
    await open(page, "busy-queue");
    await page.keyboard.press("Control+t");
    await page.keyboard.press("Meta+t");
    const input = page.locator("dialog.switcher input");
    await expect(input).toBeVisible();
    const top = (await input.boundingBox())!.y;
    await input.fill("zzzz-no-such-project");
    await expect(page.locator("dialog.switcher li.empty")).toBeVisible();
    expect((await input.boundingBox())!.y).toBe(top);
    expect(await clipped(page, ["dialog"])).toEqual([]);
  });
});
