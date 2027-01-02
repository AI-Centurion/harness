import { expect, test, vi } from "vitest";
import { googleAnswers } from "./google";

test("the mock's Drive is searched by name or link, and a document added goes on the project's context", () => {
  const addContext = vi.fn(() => true);
  const google = googleAnswers(addContext);
  const found = (query: string) => google.find_drive_items({ query }).map((i) => i.name);
  expect(google.recent_drive_items()).toHaveLength(5);
  expect(found("launch")).toEqual(["Launch plan", "Launch checklist", "Launch assets", "Launch budget"]);
  expect(found("https://drive.google.com/open?id=brief")).toEqual(["Recipe app brief"]);
  expect(google.add_drive_context({ id: "p", file: "brief" })).toBe(true);
  expect(addContext).toHaveBeenCalledWith("p", "/Users/me/harness-harness/projects/p/google-drive/Recipe app brief");
  expect(() => google.add_drive_context({ id: "p", file: "gone" })).toThrow();
});

test("the mock's account signs out and in again", () => {
  const google = googleAnswers(() => true);
  expect(google.google_sign_out()).toEqual({ email: null });
  expect(google.google_status()).toEqual({ email: null });
  expect(google.google_sign_in().email).toBe("will@acme.test");
  expect(google.google_cancel_sign_in()).toBeNull();
});
