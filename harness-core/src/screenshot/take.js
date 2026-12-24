// Saves a picture of a page in a headless browser. Run by screenshot/browser.rs as
// `node --input-type=commonjs -e <this file> -- <playwright-core's folder> <url> <file> <desktop|phone> [<button text>]`.
// Prints one JSON object: {status, title, consoleErrors} once the picture is saved, or {failed: <what>, error}, where
// <what> is "browser", "load", "click", "save" or "time".
const [playwrightFolder, url, file, size, buttonText] = process.argv.slice(1);
const { chromium } = require(playwrightFolder);

// The page has to open and the button to appear within these; a page that keeps loading in the background (a live
// connection, a stream) is pictured after SETTLE_LIMIT.
const LOAD_LIMIT = 30_000;
const CLICK_LIMIT = 10_000;
const SETTLE_LIMIT = 5_000;
const WHOLE_LIMIT = 100_000;

const pageOptions = {
  desktop: { viewport: { width: 1440, height: 900 } },
  phone: {
    viewport: { width: 393, height: 852 },
    deviceScaleFactor: 2,
    isMobile: true,
    hasTouch: true,
    userAgent: "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1",
  },
};

let step = "browser";
const print = (result) => process.stdout.write(JSON.stringify(result), () => process.exit(0));
const settle = (page) => page.waitForLoadState("networkidle", { timeout: SETTLE_LIMIT }).catch(() => {});

// The Chrome installed on this computer, else the browser Playwright downloaded.
async function launch() {
  try {
    return await chromium.launch({ channel: "chrome" });
  } catch (chromeError) {
    return chromium.launch().catch((error) => {
      throw new Error(`${chromeError.message}\n${error.message}`);
    });
  }
}

// Presses the button whose whole text is `text`, else the first one whose text holds it.
async function press(page, text) {
  const exact = page.getByRole("button", { name: text, exact: true });
  const holding = page.getByRole("button", { name: text }).or(page.locator("button").filter({ hasText: text }));
  try {
    await holding.first().waitFor({ timeout: CLICK_LIMIT });
  } catch {
    const names = (await page.getByRole("button").allInnerTexts()).map((name) => name.trim()).filter(Boolean);
    throw new Error(names.length ? `The page's buttons: ${names.slice(0, 40).join(" | ")}` : "The page shows no button with text.");
  }
  await ((await exact.count()) ? exact : holding).first().click({ timeout: CLICK_LIMIT });
}

async function take() {
  const browser = await launch();
  const page = await browser.newPage(pageOptions[size]);
  const consoleErrors = [];
  page.on("console", (message) => {
    const from = message.location().url;
    if (message.type() === "error") consoleErrors.push(message.text() + (from ? ` (${from})` : ""));
  });
  page.on("pageerror", (error) => consoleErrors.push(`Uncaught ${error}`));
  step = "load";
  const response = await page.goto(url, { waitUntil: "domcontentloaded", timeout: LOAD_LIMIT });
  await settle(page);
  if (buttonText !== undefined) {
    step = "click";
    await press(page, buttonText);
    await settle(page);
  }
  step = "save";
  // Animations are shown at their end.
  await page.screenshot({ path: file, animations: "disabled" });
  const result = { status: response?.status() ?? null, title: await page.title(), consoleErrors };
  await browser.close();
  return result;
}

setTimeout(() => print({ failed: "time", error: `Stopped after ${WHOLE_LIMIT / 1000} seconds at step "${step}".` }), WHOLE_LIMIT);
take().then(print, (error) => print({ failed: step, error: error.message }));
