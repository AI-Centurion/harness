import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { FindBar } from "../App";
import "./App.helpers";

// The find bar, Cmd/Ctrl+F. jsdom has no CSS Custom Highlight API, no checkVisibility and no scrollIntoView; these
// stand-ins record what the bar asks of them. An element with the class "hidden", or inside one, is not visible.
describe("FindBar", () => {
  class FakeHighlight {
    ranges: Range[];
    clear = vi.fn();
    constructor(...ranges: Range[]) {
      this.ranges = ranges;
    }
  }
  let highlights: Map<string, FakeHighlight>;
  let scrolled: { el: Element; arg: unknown }[];
  beforeEach(() => {
    highlights = new Map();
    vi.spyOn(highlights, "set");
    vi.spyOn(highlights, "delete");
    scrolled = [];
    vi.stubGlobal("Highlight", FakeHighlight);
    vi.stubGlobal("CSS", { highlights });
    Element.prototype.checkVisibility = function (this: Element) {
      return !this.closest(".hidden");
    };
    Element.prototype.scrollIntoView = function (this: Element, arg?: unknown) {
      scrolled.push({ el: this, arg });
    } as Element["scrollIntoView"];
  });
  // Unmount while the stand-ins are still in place: the bar clears its marks on the way out.
  afterEach(() => {
    cleanup();
    vi.useRealTimers();
    delete (Element.prototype as Partial<Element>).checkVisibility;
    delete (Element.prototype as Partial<Element>).scrollIntoView;
    document.body.innerHTML = "";
  });

  const page = (html: string) => {
    const div = document.createElement("div");
    div.id = "page";
    div.innerHTML = html;
    document.body.append(div);
    return div;
  };
  const input = () => screen.getByLabelText("Find on screen") as HTMLInputElement;
  const type = (text: string) => fireEvent.change(input(), { target: { value: text } });
  const count = () => document.querySelector(".find-bar [aria-live]")!.textContent;
  const marked = () => highlights.get("find")!.ranges.map((r) => `${r.startContainer.parentElement!.id}:${r.startOffset}-${r.endOffset}`);
  const press = (key: string, shiftKey = false) => fireEvent.keyDown(input(), { key, shiftKey });

  test("focuses and selects the input on open and again on each shortcut press", () => {
    const { rerender } = render(<FindBar focus={1} onClose={() => {}} />);
    type("abc");
    expect(document.activeElement).toBe(input());
    expect([input().selectionStart, input().selectionEnd]).toEqual([3, 3]);
    input().blur();
    rerender(<FindBar focus={2} onClose={() => {}} />);
    expect(document.activeElement).toBe(input());
    expect([input().selectionStart, input().selectionEnd]).toEqual([0, 3]);
  });

  test("shows nothing and marks nothing while the query is empty", () => {
    page(`<p id="a">apple</p>`);
    render(<FindBar focus={1} onClose={() => {}} />);
    expect(count()).toBe("");
    expect(highlights.set).not.toHaveBeenCalled();
    expect(highlights.delete).toHaveBeenCalledWith("find");
  });

  test("marks every case-insensitive match in visible page text, not overlapping, and counts them", () => {
    page(`<p id="a">Apple apPle</p><p id="b">aaaa</p><p id="c">pineapple</p>`);
    render(<FindBar focus={1} onClose={() => {}} />);
    type("APPLE");
    expect(count()).toBe("3 matches");
    expect(marked()).toEqual(["a:0-5", "a:6-11", "c:4-9"]);
    type("aa");
    expect(marked()).toEqual(["b:0-2", "b:2-4"]);
    expect(count()).toBe("2 matches");
  });

  test("says match for one and matches for none", () => {
    page(`<p id="a">kiwi</p>`);
    render(<FindBar focus={1} onClose={() => {}} />);
    type("kiwi");
    expect(count()).toBe("1 match");
    type("mango");
    expect(count()).toBe("0 matches");
    expect(marked()).toEqual([]);
  });

  test("skips the bar itself, scripts, styles, terminal helpers and hidden text", () => {
    page(
      `<p id="a">plum</p><script>plum</script><style>plum{}</style><div class="xterm-helpers"><span>plum</span></div>` +
        `<div class="xterm-accessibility"><span>plum</span></div><div class="hidden"><span>plum</span></div>`,
    );
    render(<FindBar focus={1} onClose={() => {}} />);
    type("Find");
    expect(count()).toBe("0 matches");
    type("plum");
    expect(marked()).toEqual(["a:0-4"]);
  });

  test("Enter steps forward through the matches and wraps, scrolling each into the middle", () => {
    page(`<p id="a">fig</p><p id="b">fig</p><p id="c">fig</p>`);
    render(<FindBar focus={1} onClose={() => {}} />);
    type("fig");
    press("Enter");
    expect(count()).toBe("1 of 3");
    press("Enter");
    press("Enter");
    expect(count()).toBe("3 of 3");
    press("Enter");
    expect(count()).toBe("1 of 3");
    expect(scrolled.map((s) => s.el.id)).toEqual(["a", "b", "c", "a"]);
    expect(scrolled[0].arg).toEqual({ block: "center" });
  });

  test("Shift+Enter steps backward and wraps", () => {
    page(`<p id="a">fig</p><p id="b">fig</p><p id="c">fig</p>`);
    render(<FindBar focus={1} onClose={() => {}} />);
    type("fig");
    press("Enter");
    press("Enter", true);
    expect(count()).toBe("3 of 3");
    press("Enter", true);
    expect(count()).toBe("2 of 3");
    expect(scrolled.map((s) => s.el.id)).toEqual(["a", "c", "b"]);
  });

  test("Shift+Enter before any step goes to the second match from the end", () => {
    page(`<p id="a">fig</p><p id="b">fig</p><p id="c">fig</p>`);
    render(<FindBar focus={1} onClose={() => {}} />);
    type("fig");
    press("Enter", true);
    expect(count()).toBe("2 of 3");
  });

  test("Enter with no matches does nothing", () => {
    page(`<p id="a">fig</p>`);
    render(<FindBar focus={1} onClose={() => {}} />);
    press("Enter");
    expect(count()).toBe("");
    type("date");
    press("Enter");
    expect(count()).toBe("0 matches");
    expect(scrolled).toEqual([]);
  });

  test("a new query forgets the current match", () => {
    page(`<p id="a">fig</p><p id="b">figs</p>`);
    render(<FindBar focus={1} onClose={() => {}} />);
    type("fig");
    press("Enter");
    type("figs");
    expect(count()).toBe("1 match");
  });

  test("Escape and the close button close the bar; other keys do not", () => {
    const onClose = vi.fn();
    render(<FindBar focus={1} onClose={onClose} />);
    press("a");
    expect(onClose).not.toHaveBeenCalled();
    press("Escape");
    expect(onClose).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByRole("button", { name: "Close find" }));
    expect(onClose).toHaveBeenCalledTimes(2);
  });

  test("clearing the query or closing the bar clears and removes the marks", () => {
    page(`<p id="a">lime</p>`);
    const { unmount } = render(<FindBar focus={1} onClose={() => {}} />);
    type("lime");
    const first = highlights.get("find")!;
    type("lim");
    expect(first.clear).toHaveBeenCalledTimes(1);
    const second = highlights.get("find")!;
    type("");
    expect(second.clear).toHaveBeenCalledTimes(1);
    expect(highlights.has("find")).toBe(false);
    expect(count()).toBe("");
    type("lime");
    const third = highlights.get("find")!;
    unmount();
    expect(third.clear).toHaveBeenCalledTimes(1);
    expect(highlights.has("find")).toBe(false);
  });

  test("finds again 150 ms after the last change to the page's text, but not for its own count", async () => {
    vi.useFakeTimers();
    const p = page(`<p id="a">pear</p>`);
    render(<FindBar focus={1} onClose={() => {}} />);
    type("pear");
    expect(highlights.set).toHaveBeenCalledTimes(1);
    // The count changing inside the bar alone.
    document.querySelector(".find-bar [aria-live]")!.append("!");
    await act(async () => {});
    act(() => vi.advanceTimersByTime(1000));
    expect(highlights.set).toHaveBeenCalledTimes(1);
    p.insertAdjacentHTML("beforeend", `<p id="b">pear</p>`);
    await act(async () => {});
    act(() => vi.advanceTimersByTime(100));
    p.insertAdjacentHTML("beforeend", `<p id="c">pear</p>`);
    await act(async () => {});
    act(() => vi.advanceTimersByTime(149));
    expect(highlights.set).toHaveBeenCalledTimes(1);
    act(() => vi.advanceTimersByTime(1));
    expect(highlights.set).toHaveBeenCalledTimes(2);
    expect(marked()).toEqual(["a:0-4", "b:0-4", "c:0-4"]);
    expect(count()).toBe("3 matches");
  });

  test("stops watching the page once the query changes or the bar closes", async () => {
    vi.useFakeTimers();
    const p = page(`<p id="a">pear</p>`);
    const { unmount } = render(<FindBar focus={1} onClose={() => {}} />);
    type("pear");
    p.insertAdjacentHTML("beforeend", `<p id="b">pear</p>`);
    await act(async () => {});
    type("");
    act(() => vi.advanceTimersByTime(1000));
    expect(highlights.set).toHaveBeenCalledTimes(1);
    type("pear");
    p.insertAdjacentHTML("beforeend", `<p id="c">pear</p>`);
    await act(async () => {});
    unmount();
    p.insertAdjacentHTML("beforeend", `<p id="d">pear</p>`);
    await act(async () => {});
    act(() => vi.advanceTimersByTime(1000));
    expect(highlights.set).toHaveBeenCalledTimes(2);
  });

  // A timer that fires after the bar stopped watching, as when the clear arrives too late, finds nothing again.
  test("a find timer that fires after the query changed does nothing", async () => {
    vi.useFakeTimers();
    vi.stubGlobal("clearTimeout", () => {});
    const p = page(`<p id="a">pear</p>`);
    render(<FindBar focus={1} onClose={() => {}} />);
    type("pear");
    p.insertAdjacentHTML("beforeend", `<p id="b">pear</p>`);
    await act(async () => {});
    type("");
    act(() => vi.advanceTimersByTime(1000));
    expect(highlights.set).toHaveBeenCalledTimes(1);
    expect(highlights.has("find")).toBe(false);
  });
});
