import { configDefaults, defineConfig } from "vitest/config";

const DOM_TESTS = "src/**/*.dom.test.ts";

// Separate from vite.config.ts so the tests do not load the React plugin. crapper reads coverage/lcov.info.
export default defineConfig({
  // mutator's workers link the unchanged files to the real tree. Resolved to its real path, the linked setup file is
  // outside the worker, and Vite will not load it.
  resolve: { preserveSymlinks: true },
  test: {
    // Above Vitest's 5 seconds: a Mac busy with other agents' builds can take longer to run a test.
    testTimeout: 30_000,
    // What makes `vitest --changed` (harness-command check) run every test: also the setup file and the lockfile.
    forceRerunTriggers: [...configDefaults.forceRerunTriggers, "**/package-lock.json", "**/src/test/setup.ts"],
    // e2e/ holds Playwright's browser tests, in neither project.
    projects: [
      {
        // Tests that need a page: every .test.tsx, and a .test.ts only when named .dom.test.ts, as making jsdom for a
        // file takes longer than most files' tests.
        extends: true,
        test: { name: "dom", environment: "jsdom", include: ["src/**/*.test.tsx", DOM_TESTS], setupFiles: ["src/test/setup.ts"] },
      },
      {
        extends: true,
        test: { name: "node", environment: "node", include: ["src/**/*.test.ts", "relay/src/**/*.test.ts", "relay/loader/**/*.test.js", "relay/server-pages/**/*.test.{js,ts}", "scripts/**/*.test.js", "github-runner/**/*.test.js"], exclude: [...configDefaults.exclude, DOM_TESTS] },
      },
    ],
    coverage: { provider: "v8", reporter: ["lcov", "text-summary"], include: ["src/**/*.{ts,tsx}", "relay/src/**/*.ts", "relay/loader/**/*.js", "relay/server-pages/**/*.{js,ts}", "scripts/**/*.js", "github-runner/**/*.js"] },
  },
});
