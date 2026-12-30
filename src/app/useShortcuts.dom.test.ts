// The window's keyboard shortcuts: each one's action, exact modifiers, the setup lock and guest refusals, and that a
// matched key never reaches the focused element.
import { renderHook } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { type ShortcutActions, useShortcuts } from "./useShortcuts";

// Not a Mac unless a test says so, so the shortcuts are Ctrl; Cmd alone matches none.
const platform = vi.hoisted(() => ({ mac: false }));
vi.mock("./Sidebar", () => ({
  get isMac() {
    return platform.mac;
  },
}));

function setup(state: Partial<Pick<ShortcutActions, "setupLocked" | "guest">> = {}) {
  const actions = { setupLocked: false, guest: false, openSettings: vi.fn(), openNewItem: vi.fn(), openHarnessItem: vi.fn(), openFind: vi.fn(), openSwitcher: vi.fn(), toggleChat: vi.fn(), goBack: vi.fn(), goForward: vi.fn(), ...state };
  const hook = renderHook((props: ShortcutActions) => useShortcuts(props), { initialProps: actions });
  return { ...hook, actions };
}

const press = (init: KeyboardEventInit, target: EventTarget = document.body) => {
  const e = new KeyboardEvent("keydown", { bubbles: true, cancelable: true, ctrlKey: true, ...init });
  target.dispatchEvent(e);
  return e;
};

test("each shortcut runs its action and is kept from the page", () => {
  const { actions } = setup();
  const settings = press({ key: "," });
  expect(actions.openSettings).toHaveBeenCalledTimes(1);
  expect(settings.defaultPrevented).toBe(true);
  press({ key: "n" });
  expect(actions.openNewItem).toHaveBeenLastCalledWith();
  press({ key: "N", shiftKey: true });
  expect(actions.openNewItem).toHaveBeenLastCalledWith(true);
  expect(actions.openNewItem).toHaveBeenCalledTimes(2);
  press({ key: "F" });
  expect(actions.openFind).toHaveBeenCalledTimes(1);
  press({ key: "t" });
  expect(actions.openSwitcher).toHaveBeenCalledTimes(1);
  press({ key: "F", shiftKey: true });
  expect(actions.openHarnessItem).toHaveBeenCalledTimes(1);
  expect(actions.openFind).toHaveBeenCalledTimes(1);
});

test("the wrong modifiers match nothing and the key goes on to the page", () => {
  const { actions } = setup();
  const presses = [
    press({ key: "n", ctrlKey: false }),
    press({ key: "n", ctrlKey: false, metaKey: true }),
    press({ key: "n", altKey: true }),
    press({ key: "t", shiftKey: true }),
    press({ key: "x" }),
  ];
  expect(presses.map((e) => e.defaultPrevented)).toEqual([false, false, false, false, false]);
  for (const action of [actions.openSettings, actions.openNewItem, actions.openFind, actions.openSwitcher]) expect(action).not.toHaveBeenCalled();
});

test("while setup holds the window, Settings and the project switcher stay shut, but their keys still go no further", () => {
  const { actions } = setup({ setupLocked: true });
  expect(press({ key: "," }).defaultPrevented).toBe(true);
  expect(press({ key: "t" }).defaultPrevented).toBe(true);
  expect(actions.openSettings).not.toHaveBeenCalled();
  expect(actions.openSwitcher).not.toHaveBeenCalled();
  expect(press({ key: "f", shiftKey: true }).defaultPrevented).toBe(true);
  expect(actions.openHarnessItem).not.toHaveBeenCalled();
});

test("a guest gets no project switcher, and the key goes no further", () => {
  const { actions } = setup({ guest: true });
  expect(press({ key: "t" }).defaultPrevented).toBe(true);
  expect(actions.openSwitcher).not.toHaveBeenCalled();
  press({ key: "f", shiftKey: true });
  expect(actions.openHarnessItem).not.toHaveBeenCalled();
  press({ key: "," });
  expect(actions.openSettings).toHaveBeenCalledTimes(1);
});

test("the listener, set up once, reads the values of the last render", () => {
  const { actions, rerender } = setup();
  const openSwitcher = vi.fn();
  rerender({ ...actions, guest: true });
  press({ key: "t" });
  expect(actions.openSwitcher).not.toHaveBeenCalled();
  rerender({ ...actions, openSwitcher });
  press({ key: "t" });
  expect(openSwitcher).toHaveBeenCalledTimes(1);
  expect(actions.openSwitcher).not.toHaveBeenCalled();
});

test("a listener on the focused element, as in a terminal, never sees a shortcut but sees other keys", () => {
  const { actions } = setup();
  const input = document.body.appendChild(document.createElement("textarea"));
  const seen = vi.fn();
  input.addEventListener("keydown", (e) => seen(e.key));
  input.focus();
  press({ key: "f" }, input);
  expect(actions.openFind).toHaveBeenCalledTimes(1);
  press({ key: "a" }, input);
  expect(seen.mock.calls).toEqual([["a"]]);
  input.remove();
});

test("the listener goes when the hook unmounts", () => {
  const { actions, unmount } = setup();
  unmount();
  expect(press({ key: "," }).defaultPrevented).toBe(false);
  expect(actions.openSettings).not.toHaveBeenCalled();
});

test("on a Mac, Cmd+[ and Cmd+] step back and forward", () => {
  platform.mac = true;
  try {
    const { actions } = setup();
    expect(press({ key: "[", ctrlKey: false, metaKey: true }).defaultPrevented).toBe(true);
    expect(actions.goBack).toHaveBeenCalledTimes(1);
    press({ key: "]", ctrlKey: false, metaKey: true });
    expect(actions.goForward).toHaveBeenCalledTimes(1);
    expect(press({ key: "{", ctrlKey: false, metaKey: true, shiftKey: true }).defaultPrevented).toBe(false);
  } finally {
    platform.mac = false;
  }
});

test("on a Mac, Cmd+Shift+C toggles the chat, for a guest too, but not while setup holds the window", () => {
  platform.mac = true;
  try {
    const { actions } = setup({ guest: true });
    expect(press({ key: "C", ctrlKey: false, metaKey: true, shiftKey: true }).defaultPrevented).toBe(true);
    expect(actions.toggleChat).toHaveBeenCalledTimes(1);
    const locked = setup({ setupLocked: true });
    press({ key: "C", ctrlKey: false, metaKey: true, shiftKey: true });
    expect(locked.actions.toggleChat).not.toHaveBeenCalled();
  } finally {
    platform.mac = false;
  }
});

test("elsewhere Ctrl+Shift+C is left to the page, where a terminal copies", () => {
  const { actions } = setup();
  expect(press({ key: "C", shiftKey: true }).defaultPrevented).toBe(false);
  expect(actions.toggleChat).not.toHaveBeenCalled();
});

test("elsewhere Ctrl+[ is left to the page, where a terminal reads it as Escape", () => {
  const { actions } = setup();
  expect(press({ key: "[" }).defaultPrevented).toBe(false);
  expect(press({ key: "]" }).defaultPrevented).toBe(false);
  expect(actions.goBack).not.toHaveBeenCalled();
  expect(actions.goForward).not.toHaveBeenCalled();
});
