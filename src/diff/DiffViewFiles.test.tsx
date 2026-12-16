import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { expect, test } from "vitest";
import { handlers, backend, calls, fail, later, prd, file, view, button } from "./DiffView.helpers";

test("opens and closes each file, showing what kind of change it is", async () => {
  backend({
    pull_request_diff: () =>
      prd({
        files: [
          file({ path: "new.txt", from: "old.txt", status: "renamed", lines: [{ kind: "add", text: "+hello", new: 1 }], left: 4 }),
          file({ path: "blob.bin", status: "added", binary: true }),
          file({ path: "empty.txt" }),
          file({ path: "cut.txt", left: 9 }),
        ],
      }),
    pull_request_file_diff: () => new Promise(() => {}),
  });
  const { container } = view();
  await screen.findByText(/Add things/);
  expect(screen.queryByText("This pull request changes no files.")).toBeNull();
  const renamed = button(/old\.txt → new\.txt/);
  expect(renamed.getAttribute("aria-expanded")).toBe("false");
  expect(renamed.textContent).toBe("▸old.txt → new.txtrenamed+1 −2");
  fireEvent.click(renamed);
  expect(renamed.getAttribute("aria-expanded")).toBe("true");
  expect(renamed.textContent).toContain("▾");
  expect(container.querySelector(".diff-body")!.textContent).toBe("1+hello");
  expect(button("Show 4 more lines")).toBeTruthy();
  fireEvent.click(renamed);
  expect(container.querySelector(".diff-body")).toBeNull();
  expect(screen.queryByRole("button", { name: "Show 4 more lines" })).toBeNull();
  fireEvent.click(button(/blob\.bin/));
  expect(screen.getByText("Binary file, not shown.")).toBeTruthy();
  expect(button(/blob\.bin/).textContent).toBe("▾blob.binadded+1 −2");
  fireEvent.click(button(/empty\.txt/));
  expect(screen.getByText("No changes to the text.")).toBeTruthy();
  expect(button(/empty\.txt/).querySelector(".status")).toBeNull();
  expect(calls("pull_request_file_diff")).toEqual([]);
  fireEvent.click(button(/cut\.txt/));
  expect(screen.getByRole("status", { name: "Loading diff" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Load diff" })).toBeNull();
  expect(calls("pull_request_file_diff")).toEqual([{ cwd: "/src/widgets", number: 5, path: "cut.txt" }]);
  expect(container.querySelectorAll(".diff-body")).toHaveLength(0);
});

test("a file drawn in part loads its whole diff in place of the part", async () => {
  const whole = later<unknown>();
  const lines = [
    { kind: "add", text: "+one", new: 1 },
    { kind: "add", text: "+two", new: 2 },
  ];
  backend({ pull_request_diff: () => prd({ files: [file({ path: "big.ts", lines: lines.slice(0, 1), left: 1 })] }), pull_request_file_diff: () => whole.promise });
  const { container } = view();
  await screen.findByText(/Add things/);
  fireEvent.click(button(/big\.ts/));
  expect(container.querySelector(".diff-body")!.textContent).toBe("1+one");
  fireEvent.click(button("Show 1 more line"));
  expect((button("Loading…") as HTMLButtonElement).disabled).toBe(true);
  expect(calls("pull_request_file_diff")).toEqual([{ cwd: "/src/widgets", number: 5, path: "big.ts" }]);
  await act(async () => whole.resolve({ file: file({ path: "big.ts", lines, left: 0 }) }));
  expect(container.querySelector(".diff-body")!.textContent).toBe("1+one2+two");
  expect(container.querySelector(".diff-more")).toBeNull();
});

test("a file with no lines drawn says when its diff cannot be loaded, and can try again", async () => {
  backend({ pull_request_diff: () => prd({ files: [file({ path: "big.ts", left: 3 })] }), pull_request_file_diff: fail("HTTP 502") });
  const { container } = view();
  await screen.findByText(/Add things/);
  fireEvent.click(button(/big\.ts/));
  expect(await screen.findByText("Could not load the diff: HTTP 502")).toBeTruthy();
  expect(container.querySelector(".diff-body")).toBeNull();
  handlers.pull_request_file_diff = () => ({ file: null });
  fireEvent.click(button("Try again"));
  expect(await screen.findByText("The pull request no longer changes this file.")).toBeTruthy();
});

test("keeps the files of a refresh with the same head commit, and takes them from a new one", async () => {
  backend({ pull_request_diff: () => prd({ isDraft: true, files: [file({ path: "first.txt" })] }), ready_pull_request: () => null });
  view();
  await screen.findByText(/first\.txt/);
  handlers.pull_request_diff = () => prd({ isDraft: true, files: [file({ path: "second.txt" })] });
  fireEvent.click(button("Ready for review"));
  await waitFor(() => expect(calls("pull_request_diff")).toHaveLength(2));
  await act(async () => {});
  expect(screen.getByText(/first\.txt/)).toBeTruthy();
  handlers.pull_request_diff = () => prd({ isDraft: true, headRefOid: "bbb", files: [file({ path: "second.txt" })] });
  fireEvent.click(button("Ready for review"));
  expect(await screen.findByText(/second\.txt/)).toBeTruthy();
  expect(screen.queryByText(/first\.txt/)).toBeNull();
});
