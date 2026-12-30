import { act, screen, waitFor } from "@testing-library/react";
import { expect, test } from "vitest";
import { backend, calls, fail, prd, file, view } from "./DiffView.helpers";

test("names the repository with the number for a project with several folders", async () => {
  view({ multi: true });
  expect((await screen.findByRole("heading", { level: 2 })).textContent).toBe("widgets #5 Add things");
  expect(screen.getByLabelText("Changes in pull request widgets #5")).toBeTruthy();
});

test("the pull request's changes take the keyboard's focus in the page's order", async () => {
  view();
  await screen.findByRole("heading", { level: 2 });
  expect(screen.getByLabelText(/Changes in pull request/).getAttribute("tabindex")).toBe("0");
});

test("shows the repository, branches, file counts, date and author", async () => {
  backend({
    pull_request_diff: () =>
      prd({ author: { login: "ann", name: "Ann Lee" }, files: [file({ add: 3, del: 1 }), file({ path: "b.txt", add: 4, del: 5 })] }),
  });
  const { container } = view();
  await screen.findByText(/Add things/);
  const facts = container.querySelector(".pr-facts")!;
  expect(facts.textContent).toContain("Repository acme/widgets");
  expect(facts.textContent).toContain("Branch acme/widgets/main ← feat-x");
  expect(facts.textContent).toContain("2 files changed +7 −6");
  expect(facts.textContent).toContain(`Opened ${new Date("2026-03-04T12:00:00Z").toLocaleDateString(undefined, { dateStyle: "medium" })} by ann (Ann Lee)`);
  expect(container.querySelector(".pr-meta time")!.getAttribute("dateTime")).toBe("2026-03-04T12:00:00Z");
});

test("one file, an author with only a login, no author, and a URL off GitHub", async () => {
  backend({ pull_request_diff: () => prd({ author: { login: "bob" }, files: [file()] }) });
  const { container, unmount } = view();
  await screen.findByText(/Add things/);
  expect(container.querySelector(".pr-facts")!.textContent).toContain("1 file changed +1 −2");
  expect(container.querySelector(".pr-facts")!.textContent).toMatch(/ by bob$/);
  unmount();
  backend({ pull_request_diff: () => prd({ url: "https://example.com/pull/5" }) });
  const second = view();
  await screen.findByText(/Add things/);
  expect(second.container.querySelector(".pr-facts")!.textContent).not.toContain("Repository");
  expect(second.container.querySelector(".pr-facts")!.textContent).not.toContain(" by");
});

test("shows the tokens spent on the branch, weighted by price", async () => {
  backend({ pull_request_tokens: () => [1000, 200, 3000, 400] });
  const { container } = view();
  await waitFor(() => expect(container.querySelector(".pr-tokens")).toBeTruthy());
  const tokens = container.querySelector(".pr-tokens")!;
  expect(tokens.textContent).toBe("Tokens ~2.8K estimated");
  expect(tokens.getAttribute("title")).toBe(
    "4.6K tokens: 1K input · 200 output · 3K cache read · 400 cache write\n\nTokens used by the Claude sessions that worked on this branch. The estimate weights each kind of token by its price against input: cache reads count a tenth, cache writes 1.25 times and output 5 times.",
  );
  expect(calls("pull_request_tokens")).toEqual([{ cwd: "/src/widgets", number: undefined, path: "feat-x", id: undefined }]);
});

test("no tokens line when none were spent or the count failed", async () => {
  backend({ pull_request_tokens: () => [0, 0, 0, 0] });
  const { container, unmount } = view();
  await waitFor(() => expect(calls("pull_request_tokens")).toHaveLength(1));
  await act(async () => {});
  expect(container.querySelector(".pr-tokens")).toBeNull();
  unmount();
  backend({ pull_request_tokens: fail("no usage") });
  const second = view();
  await waitFor(() => expect(calls("pull_request_tokens")).toHaveLength(2));
  await act(async () => {});
  expect(second.container.querySelector(".pr-tokens")).toBeNull();
});

test("lists reviewers with their review state", async () => {
  backend({
    pull_request_diff: () =>
      prd({ reviewers: [{ login: "ann", name: "Ann", state: "CHANGES_REQUESTED" }, { name: "Core team", state: null }, { login: "", name: "", state: "APPROVED" }] }),
  });
  const { container } = view();
  await screen.findByText(/Add things/);
  expect([...container.querySelectorAll(".pr-reviewer")].map((r) => r.textContent)).toEqual(["ann (Ann) changes requested", "Core team asked"]);
});

test("says when there are no reviewers, and nothing when GitHub could not be asked", async () => {
  backend({ pull_request_diff: () => prd({ reviewers: [] }) });
  const { unmount } = view();
  expect(await screen.findByText("No reviewers")).toBeTruthy();
  unmount();
  backend();
  view();
  await screen.findByText(/Add things/);
  expect(screen.queryByText("No reviewers")).toBeNull();
  expect(screen.queryByText("Reviewers")).toBeNull();
});

test("renders the description without its HTML comments", async () => {
  backend({ pull_request_diff: () => prd({ body: "<!-- template\nnote -->\n\nFixes the **thing**.\n<!-- end -->" }) });
  const { container } = view();
  await screen.findByText(/Add things/);
  await waitFor(() => expect(container.querySelector(".pr-description")).toBeTruthy());
  expect(container.querySelector(".pr-description")!.textContent!.trim()).toBe("Fixes the thing.");
  expect(container.querySelector(".pr-description")!.textContent).not.toContain("template");
});

test("no description for a body of only comments", async () => {
  backend({ pull_request_diff: () => prd({ body: "  <!-- only -->  " }) });
  const { container } = view();
  await screen.findByText(/Add things/);
  expect(container.querySelector(".pr-description")).toBeNull();
  expect(screen.getByText("This pull request changes no files.")).toBeTruthy();
});
