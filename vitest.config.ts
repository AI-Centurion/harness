import { defineConfig } from "vitest/config";

// Separate from vite.config.ts so the tests do not load the React plugin. crapper reads coverage/lcov.info.
export default defineConfig({
  // mutator's workers link the unchanged files to the real tree. Resolving a link to its real path would load the
  // setup file from outside the worker, which Vite refuses, and an import from the original source, not the mutant.
  resolve: { preserveSymlinks: true },
  test: {
    environment: "jsdom",
    include: ["src/**/*.test.{ts,tsx}"], // e2e/ holds Playwright's browser tests
    setupFiles: ["src/test/setup.ts"],
    coverage: { provider: "v8", reporter: ["lcov", "text-summary"], include: ["src/**/*.ts"] },
  },
});
