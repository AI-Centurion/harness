import { act, cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { expect, test } from "vitest";
import { calls, fail, later, button, dialog, escapeKept, keyKept, contextsDialog, contextsBackend, options, listbox, repoField, tab, repoTab } from "./dialogs.helpers";

test("Add project context opens as a modal on the Repo tab, with the field focused and an empty list", async () => {
  contextsBackend();
  const { field } = await repoTab();
  expect(dialog().open).toBe(true);
  expect(dialog().tabIndex).toBe(-1);
  expect(screen.getByRole("heading").textContent).toBe("Add project context");
  expect(screen.getByRole("tablist").getAttribute("aria-label")).toBe("Kind of context");
  expect(tab("Repo").getAttribute("aria-selected")).toBe("true");
  expect(tab("Repo").tabIndex).toBe(0);
  expect(tab("Folder").getAttribute("aria-selected")).toBe("false");
  expect(tab("Folder").tabIndex).toBe(-1);
  expect(screen.getByRole("tabpanel").getAttribute("aria-labelledby")).toBe("contexts-tab-repo");
  expect(field.placeholder).toBe("owner/name or clone URL");
  expect(document.activeElement).toBe(field);
  expect(screen.getByText("Nothing on the list yet.").className).toBe("muted staged-empty");
  expect(button("Add to list").disabled).toBe(true);
  expect(button("Add to project").disabled).toBe(true);
  expect(button("Cancel").disabled).toBe(false);
  expect(calls("folder_options")).toEqual([undefined]);
});

test("a failed suggestion fetch says so", async () => {
  contextsBackend({ repo_suggestions: fail("gh is not logged in"), rank_repos: () => ["x/y"] });
  contextsDialog();
  expect((await screen.findByText("No suggestions: gh is not logged in")).className).toBe("muted repo-note");
});

test("typing suggests the ranked repositories, at most eight, and clicking one fills the field and closes the list", async () => {
  const many = Array.from({ length: 10 }, (_, i) => `acme/r${i}`);
  contextsBackend({ repo_suggestions: () => many });
  const { field } = await repoTab();
  fireEvent.change(field, { target: { value: "  ACME  " } });
  await waitFor(() => expect(options()).toEqual(many.slice(0, 8)));
  expect(calls("rank_repos").at(-1)).toEqual({ query: "acme", repos: many });
  expect(field.getAttribute("aria-expanded")).toBe("true");
  expect(listbox("repo-options").hidden).toBe(false);
  const third = screen.getAllByRole("option")[2];
  expect(third.id).toBe("repo-option-2");
  expect(third.getAttribute("aria-selected")).toBe("false");
  const down = new MouseEvent("mousedown", { bubbles: true, cancelable: true });
  third.dispatchEvent(down);
  expect(down.defaultPrevented).toBe(true);
  fireEvent.click(third);
  expect(field.value).toBe("acme/r2");
  expect(options()).toEqual([]);
  expect(field.getAttribute("aria-expanded")).toBe("false");
  expect(listbox("repo-options").hidden).toBe(true);
});

test("the suggestions from an earlier open show at once on the next", async () => {
  contextsBackend({ repo_suggestions: () => ["cached/one", "cached/two"] });
  const first = await repoTab();
  cleanup();
  contextsBackend({ repo_suggestions: () => new Promise(() => {}) });
  contextsDialog();
  expect(first.field.isConnected).toBe(false);
  fireEvent.change(repoField(), { target: { value: "cached" } });
  await waitFor(() => expect(options()).toEqual(["cached/one", "cached/two"]));
});

test("a clone URL, an exact suggestion and blank text suggest nothing", async () => {
  contextsBackend();
  const { field } = await repoTab();
  for (const value of ["https://github.com/acme/x", "http://x", "git@github.com:acme/x", "ssh://git@x", "ACME/Widgets", "   "]) {
    fireEvent.change(field, { target: { value } });
    await act(async () => {});
    expect(options()).toEqual([]);
  }
  expect(calls("rank_repos")).toEqual([]);
});

test("a ranking that fails shows no suggestions", async () => {
  contextsBackend({ rank_repos: fail("no ranking") });
  const { field } = await repoTab();
  fireEvent.change(field, { target: { value: "acme" } });
  await waitFor(() => expect(calls("rank_repos")).toHaveLength(1));
  await act(async () => {});
  expect(options()).toEqual([]);
});

test("a ranking that answers after the text changed is dropped, whether it succeeds or fails", async () => {
  const replies = [later<string[]>(), later<string[]>(), later<string[]>()];
  const [first, second, third] = replies;
  contextsBackend({ rank_repos: () => replies.shift()!.promise });
  const { field } = await repoTab();
  fireEvent.change(field, { target: { value: "a" } });
  await waitFor(() => expect(calls("rank_repos")).toHaveLength(1));
  fireEvent.change(field, { target: { value: "ac" } });
  await waitFor(() => expect(calls("rank_repos")).toHaveLength(2));
  fireEvent.change(field, { target: { value: "acm" } });
  await waitFor(() => expect(calls("rank_repos")).toHaveLength(3));
  await act(async () => {
    first.resolve(["stale/one"]);
    second.reject("stale failure");
    third.resolve(["acme/widgets"]);
  });
  expect(options()).toEqual(["acme/widgets"]);
});

test("arrow keys move through the suggestions, stopping at the last and going back to the text above the first", async () => {
  contextsBackend();
  const { field } = await repoTab();
  fireEvent.change(field, { target: { value: "acme" } });
  await waitFor(() => expect(options()).toEqual(["acme/widgets", "acme/gadgets", "acme/wonders"]));
  const selected = () => screen.getAllByRole("option").map((o) => o.getAttribute("aria-selected"));
  expect(field.getAttribute("aria-activedescendant")).toBeNull();
  expect(keyKept(field, "ArrowDown")).toBe(true);
  expect(selected()).toEqual(["true", "false", "false"]);
  expect(field.getAttribute("aria-activedescendant")).toBe("repo-option-0");
  keyKept(field, "ArrowDown");
  keyKept(field, "ArrowDown");
  keyKept(field, "ArrowDown");
  expect(field.getAttribute("aria-activedescendant")).toBe("repo-option-2");
  expect(keyKept(field, "ArrowUp")).toBe(true);
  expect(field.getAttribute("aria-activedescendant")).toBe("repo-option-1");
  keyKept(field, "ArrowUp");
  keyKept(field, "ArrowUp");
  keyKept(field, "ArrowUp");
  expect(field.getAttribute("aria-activedescendant")).toBeNull();
  expect(selected()).toEqual(["false", "false", "false"]);
  expect(keyKept(field, "a")).toBe(false);
  // Enter with nothing highlighted is left to submit the form.
  expect(keyKept(field, "Enter")).toBe(false);
  expect(options()).toEqual(["acme/widgets", "acme/gadgets", "acme/wonders"]);
  keyKept(field, "ArrowDown");
  keyKept(field, "ArrowDown");
  expect(keyKept(field, "Enter")).toBe(true);
  expect(field.value).toBe("acme/gadgets");
  expect(options()).toEqual([]);
});

test("typing again clears the highlight", async () => {
  contextsBackend();
  const { field } = await repoTab();
  fireEvent.change(field, { target: { value: "acme" } });
  await waitFor(() => expect(options()).toHaveLength(3));
  keyKept(field, "ArrowDown");
  expect(field.getAttribute("aria-activedescendant")).toBe("repo-option-0");
  fireEvent.change(field, { target: { value: "acme/w" } });
  await waitFor(() => expect(options()).toEqual(["acme/widgets", "acme/wonders"]));
  expect(field.getAttribute("aria-activedescendant")).toBeNull();
});

test("Escape closes an open list of suggestions first, then the dialog", async () => {
  contextsBackend();
  const { field } = await repoTab();
  fireEvent.change(field, { target: { value: "acme" } });
  await waitFor(() => expect(options()).toHaveLength(3));
  expect(escapeKept()).toBe(true);
  expect(keyKept(field, "Escape")).toBe(true);
  expect(options()).toEqual([]);
  expect(keyKept(field, "Escape")).toBe(false);
  expect(escapeKept()).toBe(false);
});

test("leaving the field closes the list, and typing opens it again", async () => {
  contextsBackend();
  const { field } = await repoTab();
  fireEvent.change(field, { target: { value: "acme" } });
  await waitFor(() => expect(options()).toHaveLength(3));
  fireEvent.blur(field);
  expect(options()).toEqual([]);
  fireEvent.change(field, { target: { value: "acme/" } });
  await waitFor(() => expect(options()).toHaveLength(3));
});
