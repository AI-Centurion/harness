import { defineConfig } from "vitest/config";

// Separate from vite.config.ts so the tests do not load the React plugin. crapper reads coverage/lcov.info.
export default defineConfig({
  test: {
    environment: "jsdom",
    include: ["src/**/*.test.{ts,tsx}"], // e2e/ holds Playwright's browser tests
    setupFiles: ["src/test/setup.ts"],
    coverage: { provider: "v8", reporter: ["lcov", "text-summary"], include: ["src/**/*.ts"] },
  },
});
