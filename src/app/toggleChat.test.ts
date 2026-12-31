import { expect, test, vi } from "vitest";
import { type ChatToggle, toggleChat } from "./toggleChat";

function chat(state: Partial<ChatToggle> = {}) {
  const c = { on: true, embedded: true, narrow: false, queueOpen: false, queueClosed: false, drawerOpen: false, setDrawerOpen: vi.fn(), fold: { open: true, toggle: vi.fn(), show: vi.fn() }, openQueue: vi.fn(), showQueue: vi.fn(), ...state };
  toggleChat(c);
  return c;
}

test("does nothing while Collaborate is not shown", () => {
  const c = chat({ on: false });
  expect(c.fold.toggle).not.toHaveBeenCalled();
  expect(c.setDrawerOpen).not.toHaveBeenCalled();
});

test("the separate drawer opens when shut and shuts when open", () => {
  expect(chat({ embedded: false }).setDrawerOpen).toHaveBeenCalledWith(true);
  expect(chat({ embedded: false, drawerOpen: true }).setDrawerOpen).toHaveBeenCalledWith(false);
});

test("embedded in the queue column, it folds an unfolded chat and unfolds a folded one", () => {
  expect(chat().fold.toggle).toHaveBeenCalledTimes(1);
  const c = chat({ fold: { open: false, toggle: vi.fn(), show: vi.fn() } });
  expect(c.fold.show).toHaveBeenCalledTimes(1);
  expect(c.openQueue).not.toHaveBeenCalled();
});

test("on a narrow window it folds the chat only while the queue drawer is open, else opens the drawer", () => {
  expect(chat({ narrow: true, queueOpen: true }).fold.toggle).toHaveBeenCalledTimes(1);
  const c = chat({ narrow: true });
  expect(c.openQueue).toHaveBeenCalledTimes(1);
  expect(c.fold.show).toHaveBeenCalledTimes(1);
  expect(c.fold.toggle).not.toHaveBeenCalled();
});
