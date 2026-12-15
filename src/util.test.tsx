import { afterEach, describe, expect, test, vi } from "vitest";
import { makePr } from "./mock/fixtures";
import { forgetMergedPr, noAutocomplete, PR_CACHE_KEY, PR_MERGED_EVENT, prCache, prCacheAt } from "./util";

noAutocomplete();

const add = (html: string) => {
  const host = document.createElement("div");
  host.innerHTML = html;
  document.body.append(host);
  return host;
};
const tick = () => new Promise((r) => setTimeout(r));

afterEach(() => (document.body.innerHTML = ""));

describe("noAutocomplete", () => {
  test("a text field already in the page is switched off on focus", () => {
    const host = add('<input id="a"><textarea id="b"></textarea>');
    for (const el of host.querySelectorAll<HTMLElement>("input, textarea")) {
      el.dispatchEvent(new FocusEvent("focusin", { bubbles: true }));
      expect(el.getAttribute("autocomplete")).toBe("off");
      expect(el.getAttribute("autocorrect")).toBe("off");
    }
  });

  test("a field added to the page later is switched off before it gets focus", async () => {
    const host = add("<p></p>");
    const field = document.createElement("input");
    host.append(field);
    const nested = add("<section><textarea></textarea></section>");
    await tick();
    expect(field.getAttribute("autocomplete")).toBe("off");
    expect(nested.querySelector("textarea")!.getAttribute("autocomplete")).toBe("off");
  });

  test("an added field that is itself an input, and an added text node, are handled", async () => {
    const input = document.createElement("input");
    document.body.append(input, document.createTextNode("x"));
    await tick();
    expect(input.getAttribute("autocorrect")).toBe("off");
  });

  test("checkboxes, radios, ranges and buttons are left alone", () => {
    const host = add(
      '<input type="checkbox"><input type="radio"><input type="range"><input type="button"><input type="submit"><button></button>',
    );
    for (const el of host.children) el.dispatchEvent(new FocusEvent("focusin", { bubbles: true }));
    for (const el of host.children) expect(el.hasAttribute("autocomplete")).toBe(false);
  });

  test("focus on the document itself does nothing", () => {
    document.dispatchEvent(new FocusEvent("focusin"));
  });

  test("fields already in a document are switched off when the helper runs", () => {
    const doc = document.implementation.createHTMLDocument("");
    doc.body.innerHTML = "<input><textarea></textarea>";
    noAutocomplete(doc);
    expect(doc.querySelector("input")!.getAttribute("autocomplete")).toBe("off");
    expect(doc.querySelector("textarea")!.getAttribute("autocorrect")).toBe("off");
  });
});

describe("forgetMergedPr", () => {
  afterEach(() => {
    prCache.clear();
    prCacheAt.clear();
    localStorage.clear();
  });

  test("drops the pull request from its folder's cached list, stamps and saves it, and tells the sweep", () => {
    prCache.set("/a", [makePr(1), makePr(2)]);
    const told: unknown[] = [];
    const listen = (e: Event) => told.push((e as CustomEvent).detail);
    addEventListener(PR_MERGED_EVENT, listen);
    try {
      forgetMergedPr("/a", 1);
    } finally {
      removeEventListener(PR_MERGED_EVENT, listen);
    }
    expect(prCache.get("/a")).toEqual([makePr(2)]);
    expect(prCacheAt.get("/a")).toBeGreaterThan(0);
    expect(JSON.parse(localStorage.getItem(PR_CACHE_KEY)!)).toEqual({ "/a": [makePr(2)] });
    expect(told).toEqual([{ cwd: "/a", number: 1 }]);
  });

  test("a folder with no cached list gets none", () => {
    forgetMergedPr("/a", 1);
    expect(prCache.has("/a")).toBe(false);
    expect(prCacheAt.has("/a")).toBe(false);
  });

  test("a cache that cannot be saved still drops the pull request", () => {
    prCache.set("/a", [makePr(1)]);
    const setItem = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("full");
    });
    try {
      forgetMergedPr("/a", 1);
    } finally {
      setItem.mockRestore();
    }
    expect(prCache.get("/a")).toEqual([]);
  });
});
