import { afterEach, describe, expect, test } from "vitest";
import { noAutocomplete } from "./util";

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
