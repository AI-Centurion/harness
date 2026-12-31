import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { expect, test } from "vitest";
import { backend, calls, later, prd, file, view, button } from "./DiffView.helpers";

const switchOf = (path: RegExp) => button(path).parentElement!.querySelector<HTMLButtonElement>('[role="switch"]');

test("only a Markdown file that is still there has the code and document switch", async () => {
  backend({
    pull_request_diff: () =>
      prd({
        files: [
          file({ path: "README.md" }),
          file({ path: "docs/Guide.MARKDOWN" }),
          file({ path: "gone.md", status: "deleted" }),
          file({ path: "odd.md", binary: true }),
          file({ path: "a.txt" }),
        ],
      }),
  });
  view();
  await screen.findByText(/Add things/);
  expect(switchOf(/README\.md/)).toBeTruthy();
  expect(switchOf(/Guide\.MARKDOWN/)).toBeTruthy();
  expect(switchOf(/gone\.md/)).toBeNull();
  expect(switchOf(/odd\.md/)).toBeNull();
  expect(switchOf(/a\.txt/)).toBeNull();
});

test("the switch opens the file's changes as a document at the head commit, and back to its changed lines", async () => {
  const text = later<string>();
  backend({
    pull_request_diff: () => prd({ files: [file({ path: "docs/README.md", lines: [{ kind: "add", text: "+# Title", new: 1 }] })] }),
    pull_request_text: () => text.promise,
  });
  const { container } = view();
  await screen.findByText(/Add things/);
  const toggle = switchOf(/README\.md/)!;
  expect(toggle.getAttribute("aria-checked")).toBe("false");
  expect(toggle.getAttribute("aria-label")).toBe("Show the changes as a document");
  expect(toggle.title).toBe("Show the changes as a document");
  fireEvent.click(toggle);
  expect(toggle.getAttribute("aria-checked")).toBe("true");
  expect(toggle.title).toBe("Show the changed lines");
  expect(button(/README\.md/).getAttribute("aria-expanded")).toBe("true");
  expect(screen.getByText("Loading…")).toBeTruthy();
  expect(calls("pull_request_text")).toEqual([{ cwd: "/src/widgets", reference: "aaa", path: "docs/README.md" }]);
  await act(async () => text.resolve("# Title\n\nSome *words*."));
  expect(container.querySelector(".diff-document ins.document-added h1")!.textContent).toBe("Title");
  expect(container.querySelector(".diff-body")).toBeNull();
  fireEvent.click(toggle);
  expect(container.querySelector(".diff-document")).toBeNull();
  expect(container.querySelector(".diff-body")!.textContent).toBe("1+# Title");
  // Closing the file keeps the document view for when it opens again.
  fireEvent.click(toggle);
  fireEvent.click(button(/README\.md/));
  expect(container.querySelector(".diff-document")).toBeNull();
  fireEvent.click(button(/README\.md/));
  await waitFor(() => expect(container.querySelector(".diff-document h1")).toBeTruthy());
});

test("a document that cannot be loaded says why, and a closed one drops its late answer", async () => {
  const late = later<string>();
  backend({ pull_request_diff: () => prd({ files: [file({ path: "a.md" }), file({ path: "b.md" })] }), pull_request_text: ({ path }) => (path === "a.md" ? late.promise : Promise.reject("Not Found")) });
  const { container } = view();
  await screen.findByText(/Add things/);
  fireEvent.click(switchOf(/b\.md/)!);
  expect(await screen.findByText("Could not load the document: Not Found")).toBeTruthy();
  fireEvent.click(switchOf(/a\.md/)!);
  fireEvent.click(button(/a\.md/));
  await act(async () => late.resolve("# Late"));
  expect(container.querySelector(".diff-document")).toBeNull();
});

test("a document's relative image shows the repository's image at the head commit", async () => {
  backend({
    pull_request_diff: () => prd({ files: [file({ path: "docs/guide.md", lines: [{ kind: "add", text: "+![Shot](../img/shot.png)", new: 1 }] })] }),
    pull_request_text: () => "![Shot](../img/shot.png)",
    pull_request_file_image: () => "data:image/png;base64,AAAA",
  });
  view();
  await screen.findByText(/Add things/);
  fireEvent.click(switchOf(/guide\.md/)!);
  expect(((await screen.findByAltText("Shot")) as HTMLImageElement).src).toBe("data:image/png;base64,AAAA");
  expect(calls("pull_request_file_image")).toEqual([{ cwd: "/src/widgets", reference: "aaa", path: "img/shot.png" }]);
});

test("an image file shows as an image: before and after when changed, one when added or deleted", async () => {
  backend({
    pull_request_diff: () =>
      prd({
        files: [
          file({ path: "new.png", from: "new.png", status: "added", binary: true }),
          file({ path: "old.gif", from: "old.gif", status: "deleted", binary: true }),
          file({ path: "logo2.webp", from: "logo.webp", status: "renamed", binary: true }),
          file({ path: "lfs.jpg", lines: [{ kind: "add", text: "+oid sha256:1", new: 1 }] }),
        ],
      }),
    pull_request_file_image: ({ reference, path }) => (path === "old.gif" ? Promise.reject("Not Found") : `data:image/png;base64,${reference}-${path}`),
  });
  const { container } = view();
  await screen.findByText(/Add things/);
  fireEvent.click(button(/new\.png/));
  expect(((await screen.findByAltText("new.png")) as HTMLImageElement).src).toBe("data:image/png;base64,aaa-new.png");
  fireEvent.click(button(/old\.gif/));
  expect(await screen.findByText(/\(image not shown: Not Found\)/)).toBeTruthy();
  fireEvent.click(button(/logo2\.webp/));
  expect(((await screen.findByAltText("logo.webp")) as HTMLImageElement).src).toBe("data:image/png;base64,main-logo.webp");
  expect(((await screen.findByAltText("logo2.webp")) as HTMLImageElement).src).toBe("data:image/png;base64,aaa-logo2.webp");
  expect([...container.querySelectorAll("figcaption")].map((c) => c.textContent)).toEqual(["Before", "After"]);
  expect(calls("pull_request_file_image")).toContainEqual({ cwd: "/src/widgets", reference: "main", path: "old.gif" });
  // A Git LFS pointer is text: the Mac swaps it for its image, and its text changes show below.
  fireEvent.click(button(/lfs\.jpg/));
  expect(((await screen.findByAltText("lfs.jpg")) as HTMLImageElement).src).toBe("data:image/png;base64,aaa-lfs.jpg");
  expect(container.querySelector(".diff-body")!.textContent).toBe("1+oid sha256:1");
});

test("an SVG shows before and after, with its text changes below", async () => {
  backend({
    pull_request_diff: () => prd({ files: [file({ path: "logo.svg", from: "logo.svg", lines: [{ kind: "add", text: "+<svg/>", new: 1 }] })] }),
    pull_request_file_image: ({ reference }) => `data:image/svg+xml;base64,${reference}`,
  });
  const { container } = view();
  await screen.findByText(/Add things/);
  fireEvent.click(button(/logo\.svg/));
  expect((await screen.findAllByAltText("logo.svg")).map((i) => (i as HTMLImageElement).src)).toEqual(["data:image/svg+xml;base64,main", "data:image/svg+xml;base64,aaa"]);
  expect(container.querySelector(".diff-body")!.textContent).toBe("1+<svg/>");
});
