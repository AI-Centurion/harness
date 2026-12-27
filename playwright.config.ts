// The browser checks of the UI on the mocked back end (mock.html, src/mock/): in Chromium, at a desktop
// size and at a phone size below the phone layout's 700px (util.tsx `phoneLayout`). The Mac app's window and the iPhone
// draw with WebKit, so a fault only WebKit has does not show here.
import { defineConfig, devices } from "@playwright/test";

// Not Tauri's 1420, so a running `npm run dev` does not answer in place of this tree's own server.
const port = Number(process.env.E2E_PORT ?? 1430);

export default defineConfig({
  testDir: "e2e",
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  reporter: [["list"]],
  // Above Playwright's 30 and 5 seconds: a Mac busy with other agents' builds can take longer to load the app.
  timeout: 120_000,
  expect: { timeout: 30_000, toHaveScreenshot: { maxDiffPixelRatio: 0.01 } },
  // The screenshots are those of GitHub's Linux runners (.github/workflows/e2e.yml): fonts are drawn differently
  // elsewhere, so other systems run every other check and compare no screenshot.
  ignoreSnapshots: process.platform !== "linux",
  // UTC, so the chat's clock times match the screenshots wherever they are taken.
  use: { baseURL: `http://localhost:${port}/mock.html`, timezoneId: "UTC", browserName: "chromium" },
  projects: [
    { name: "desktop", use: { ...devices["Desktop Chrome"], viewport: { width: 1440, height: 900 } } },
    { name: "phone", use: { ...devices["iPhone 15"], deviceScaleFactor: 2 } },
  ],
  webServer: { command: `npx vite --port ${port} --strictPort`, url: `http://localhost:${port}/mock.html`, reuseExistingServer: false },
});
