import { fireEvent, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { id, row, trigger, menu, item } from "./ProjectRow.helpers";

test("the actions button opens the menu at the sidebar's right edge, level with the row, its first item focused", () => {
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    return (this.classList.contains("sidebar") ? { right: 240, top: 0 } : { right: 0, top: 100 }) as DOMRect;
  });
  vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(300);
  row();
  expect(trigger().getAttribute("aria-expanded")).toBe("false");
  expect(trigger().id).toBe(`actions-${id}`);
  expect(trigger().getAttribute("aria-haspopup")).toBe("menu");
  fireEvent.click(trigger());
  expect(trigger().getAttribute("aria-expanded")).toBe("true");
  expect(menu()!.getAttribute("aria-label")).toBe("Actions for Proj");
  expect(menu()!.style.left).toBe("240px");
  expect(menu()!.style.top).toBe("100px");
  expect(document.activeElement).toBe(item("Metrics…"));
  expect(screen.getAllByRole("menuitem").map((b) => b.textContent)).toEqual([
    "Metrics…",
    "Project settings…",
    "Archive",
    "Delete project…",
  ]);
  const toggle = screen.getByRole("menuitemcheckbox", { name: "Automatic account switching" });
  expect(toggle.getAttribute("aria-checked")).toBe("false");
  expect(toggle.getAttribute("title")).toBe("Move to the next Claude account when one reaches its switch threshold");
});

test("the menu stays inside the window: pulled up from the bottom, never above the top", () => {
  let top = 600;
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    return (this.classList.contains("sidebar") ? { right: 10, top: 0 } : { right: 0, top }) as DOMRect;
  });
  vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(300);
  row();
  fireEvent.click(trigger());
  expect(menu()!.style.top).toBe(`${window.innerHeight - 300}px`);
  fireEvent.keyDown(menu()!, { key: "Escape" });
  top = -50;
  fireEvent.click(trigger());
  expect(menu()!.style.top).toBe("0px");
});

test("a right click on the row opens the menu, its default prevented", () => {
  row();
  expect(fireEvent.contextMenu(document.querySelector("li.row")!)).toBe(false);
  expect(menu()).toBeTruthy();
});

test("the context menu key and Shift+F10 open the menu; F10 alone does not", () => {
  row();
  const li = document.querySelector("li.row")!;
  expect(fireEvent.keyDown(li, { key: "F10" })).toBe(true);
  expect(menu()).toBeNull();
  expect(fireEvent.keyDown(li, { key: "x", shiftKey: true })).toBe(true);
  expect(menu()).toBeNull();
  expect(fireEvent.keyDown(li, { key: "F10", shiftKey: true })).toBe(false);
  expect(menu()).toBeTruthy();
  fireEvent.keyDown(menu()!, { key: "Escape" });
  expect(fireEvent.keyDown(li, { key: "ContextMenu" })).toBe(false);
  expect(menu()).toBeTruthy();
});

test("scrolling the sidebar or resizing the window closes the menu, and then neither is listened to", () => {
  row();
  const sidebar = document.querySelector(".sidebar")!;
  const removeSidebar = vi.spyOn(sidebar, "removeEventListener");
  const removeWindow = vi.spyOn(window, "removeEventListener");
  fireEvent.click(trigger());
  fireEvent.scroll(sidebar);
  expect(menu()).toBeNull();
  expect(removeSidebar).toHaveBeenCalledWith("scroll", expect.any(Function), true);
  expect(removeWindow).toHaveBeenCalledWith("resize", expect.any(Function));
  fireEvent.click(trigger());
  fireEvent(window, new Event("resize"));
  expect(menu()).toBeNull();
});

test("arrow keys, Home and End move through the menu and wrap; Escape closes it and focuses the actions button", () => {
  row();
  fireEvent.click(trigger());
  const items = [...menu()!.querySelectorAll("button")];
  const key = (k: string) => fireEvent.keyDown(document.activeElement!, { key: k });
  expect(key("ArrowUp")).toBe(false);
  expect(document.activeElement).toBe(items[items.length - 1]);
  key("ArrowDown");
  expect(document.activeElement).toBe(items[0]);
  key("ArrowDown");
  expect(document.activeElement).toBe(items[1]);
  key("End");
  expect(document.activeElement).toBe(items[items.length - 1]);
  key("Home");
  expect(document.activeElement).toBe(items[0]);
  key("ArrowUp");
  key("ArrowUp");
  expect(document.activeElement).toBe(items[items.length - 2]);
  expect(key("Escape")).toBe(false);
  expect(menu()).toBeNull();
  expect(document.activeElement).toBe(trigger());
});

test("other keys in the menu pass through to the row", () => {
  const r = row();
  fireEvent.click(trigger());
  expect(fireEvent.keyDown(document.activeElement!, { key: "a" })).toBe(true);
  expect(r.outside.onKeyDown).toHaveBeenCalledTimes(1);
  fireEvent.keyDown(document.activeElement!, { key: "ArrowDown" });
  fireEvent.keyDown(document.activeElement!, { key: "Escape" });
  expect(r.outside.onKeyDown).toHaveBeenCalledTimes(1);
  fireEvent.click(trigger());
  expect(menu()).toBeTruthy();
});

test("the menu has no item for adding a Remote Control or cloud session", () => {
  row();
  fireEvent.click(trigger());
  expect(menu()!.textContent).not.toContain("Add Claude cloud session");
  expect(menu()!.textContent).not.toContain("Add Remote Control session");
});
