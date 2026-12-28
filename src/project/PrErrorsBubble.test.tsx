// The warning's bubble (PrErrorsWarning, useBubble), with the popover calls a browser makes stubbed: jsdom has none.
import { fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { PrErrorsWarning } from "./PrErrorsWarning";

const toggle = (el: HTMLElement, newState: string) => {
  for (const type of ["beforetoggle", "toggle"]) fireEvent(el, Object.assign(new Event(type), { newState }));
};
const show = vi.fn(function (this: HTMLElement) {
  toggle(this, "open");
});
const hide = vi.fn(function (this: HTMLElement) {
  toggle(this, "closed");
});

beforeEach(() => {
  Object.assign(HTMLElement.prototype, { showPopover: show, hidePopover: hide });
  show.mockClear();
  hide.mockClear();
});
afterEach(() => {
  delete (HTMLElement.prototype as Partial<HTMLElement>).showPopover;
  delete (HTMLElement.prototype as Partial<HTMLElement>).hidePopover;
});

const errors = [
  { repositories: "alpha, beta", message: "rate limit" },
  { repositories: "gamma", message: "HTTP 503" },
];
const warning = () => screen.getByRole("button", { name: "Pull request errors" });
const bubble = () => document.querySelector<HTMLElement>(".help-bubble")!;

test("renders nothing without errors", () => {
  const { container } = render(<PrErrorsWarning errors={[]} />);
  expect(container.innerHTML).toBe("");
});

test("lists each message after its repositories, in a bubble the button targets", () => {
  render(<PrErrorsWarning errors={errors} />);
  expect([...bubble().querySelectorAll("p")].map((p) => p.innerHTML)).toEqual(["<strong>alpha, beta</strong> rate limit", "<strong>gamma</strong> HTTP 503"]);
  expect(warning().getAttribute("popovertarget")).toBe(bubble().id);
  expect(bubble().getAttribute("popover")).toBe("auto");
});

test("hovering opens the bubble under the button, and leaving closes it", () => {
  render(<PrErrorsWarning errors={errors} />);
  vi.spyOn(warning(), "getBoundingClientRect").mockReturnValue({ left: 20, top: 10, bottom: 30 } as DOMRect);
  fireEvent.mouseEnter(warning());
  expect(show).toHaveBeenCalledTimes(1);
  expect(bubble().style.top).toBe("36px");
  expect(bubble().style.left).toBe("20px");
  expect(bubble().style.width).toBe("300px");
  fireEvent.mouseLeave(warning());
  expect(hide).toHaveBeenCalledTimes(1);
});

test("in the lower half of the window it opens over the button, kept inside the window's sides", () => {
  render(<PrErrorsWarning errors={errors} />);
  vi.spyOn(warning(), "getBoundingClientRect").mockReturnValue({ left: innerWidth - 10, top: innerHeight - 40, bottom: innerHeight - 20 } as DOMRect);
  fireEvent.mouseEnter(warning());
  expect(bubble().style.bottom).toBe("46px");
  expect(bubble().style.top).toBe("");
  expect(bubble().style.left).toBe(`${innerWidth - 306}px`);
});

test("a button whose foot is at the middle of the window counts as in the lower half", () => {
  render(<PrErrorsWarning errors={errors} />);
  vi.spyOn(warning(), "getBoundingClientRect").mockReturnValue({ left: 20, top: innerHeight / 2 - 20, bottom: innerHeight / 2 } as DOMRect);
  fireEvent.mouseEnter(warning());
  expect(bubble().style.bottom).toBe(`${innerHeight / 2 + 26}px`);
  expect(bubble().style.top).toBe("");
});

test("a bubble placed at the window's left edge keeps a gap", () => {
  render(<PrErrorsWarning errors={errors} />);
  vi.spyOn(warning(), "getBoundingClientRect").mockReturnValue({ left: -50, top: 0, bottom: 0 } as DOMRect);
  fireEvent.mouseEnter(warning());
  expect(bubble().style.left).toBe("6px");
});

test("a click on a bubble the pointer opened keeps it open after the pointer leaves", () => {
  render(<PrErrorsWarning errors={errors} />);
  fireEvent.mouseEnter(warning());
  expect(fireEvent.click(warning())).toBe(false);
  fireEvent.mouseLeave(warning());
  expect(hide).not.toHaveBeenCalled();
});

test("a click with no bubble opened by the pointer is left to the button's own toggle", () => {
  render(<PrErrorsWarning errors={errors} />);
  expect(fireEvent.click(warning())).toBe(true);
  fireEvent.mouseLeave(warning());
  expect(hide).not.toHaveBeenCalled();
});

test("hovering a bubble already open does not open it again, and leaving leaves it open", () => {
  render(<PrErrorsWarning errors={errors} />);
  toggle(bubble(), "open");
  fireEvent.mouseEnter(warning());
  fireEvent.mouseLeave(warning());
  expect(show).not.toHaveBeenCalled();
  expect(hide).not.toHaveBeenCalled();
});

test("a scroll behind an open bubble closes it; a scroll inside it, or with it closed, does not", () => {
  render(<PrErrorsWarning errors={errors} />);
  fireEvent.scroll(document);
  expect(hide).not.toHaveBeenCalled();
  toggle(bubble(), "open");
  fireEvent.scroll(bubble());
  expect(hide).not.toHaveBeenCalled();
  fireEvent.scroll(document);
  expect(hide).toHaveBeenCalledTimes(1);
  fireEvent.scroll(document);
  expect(hide).toHaveBeenCalledTimes(1);
});
