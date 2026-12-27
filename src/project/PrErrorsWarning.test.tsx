import { fireEvent, screen, waitFor } from "@testing-library/react";
import { expect, test } from "vitest";
import { backend, folder, panel, heading, prErrors } from "./SessionPanel.helpers";
import { listPrErrors } from "./prErrorList";

test("listPrErrors gives each message once after its repositories, a repository error in place of its folder's list error", () => {
  const label = (cwd: string) => cwd.slice(1);
  expect(listPrErrors({ "/b": "not a repository" }, { "/a": "rate limit", "/b": "rate limit", "/c": "rate limit" }, label)).toEqual([
    { repositories: "a, c", message: "rate limit" },
    { repositories: "b", message: "not a repository" },
  ]);
  expect(listPrErrors({}, {}, label)).toEqual([]);
});

test("the warning stays on the Pull requests heading when it folds, and pressing it does not fold the group", async () => {
  backend({
    pull_requests: () => {
      throw "HTTP 503";
    },
  });
  panel({ cwds: [folder("alpha")] });
  await waitFor(() => expect(prErrors()).toEqual(["alpha HTTP 503"]));
  fireEvent.click(screen.getByRole("button", { name: "Pull request errors" }));
  expect(heading("Pull requests")).toBeTruthy();
  fireEvent.click(heading("Pull requests"));
  expect(await screen.findByRole("button", { name: /^Pull requests/, expanded: false })).toBeTruthy();
  expect(screen.getByRole("button", { name: "Pull request errors" }).closest(".shut-warning")).toBeTruthy();
});
