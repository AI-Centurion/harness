import { defineConfig } from "vitest/config";

// Separate from vite.config.ts so the tests do not load the React plugin. crapper reads coverage/lcov.info.
export default defineConfig({
  // mutator's workers link the unchanged files to the real tree. Resolved to its real path, the linked setup file is
  // outside the worker, and Vite will not load it.
  resolve: { preserveSymlinks: true },
  test: {
    environment: "jsdom",
    include: ["src/**/*.test.{ts,tsx}", "relay/src/**/*.test.ts", "relay/loader/**/*.test.js"], // e2e/ holds Playwright's browser tests
    setupFiles: ["src/test/setup.ts"],
    // Above Vitest's 5 seconds: a Mac busy with other agents' builds can take longer to run a test.
    testTimeout: 30_000,
    coverage: { provider: "v8", reporter: ["lcov", "text-summary"], include: ["src/**/*.{ts,tsx}", "relay/src/**/*.ts", "relay/loader/**/*.js"] },
  },
});
