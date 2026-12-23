import { expect, test } from "vitest";
import { withWorkerLocation, workerLocation } from "./workerLocation";

// The same texts as src-tauri/src/queue/tests/worker_location.rs, whose rule this copies.
test("the last worker location line decides, and none means the Mac", () => {
  expect(workerLocation("Fix it.\nWorker location: GitHub")).toBe("GitHub");
  expect(workerLocation("- **Worker location:** github.")).toBe("GitHub");
  expect(workerLocation("Worker location: GitHub\nWorker location: Mac")).toBe("Mac");
  expect(workerLocation("Fix it on GitHub.")).toBe("Mac");
});

test("a new location replaces the last line, or is added at the end", () => {
  expect(withWorkerLocation("Fix it.\n- **Worker location:** github.\nAutomerge: yes\n", "Mac")).toBe("Fix it.\nWorker location: Mac\nAutomerge: yes\n");
  expect(withWorkerLocation("worker location: Mac\nWorker location: Mac", "GitHub")).toBe("worker location: Mac\nWorker location: GitHub");
  expect(withWorkerLocation("Fix it on GitHub: now.\n", "GitHub")).toBe("Fix it on GitHub: now.\n\nWorker location: GitHub");
  expect(withWorkerLocation("", "GitHub")).toBe("Worker location: GitHub");
});
