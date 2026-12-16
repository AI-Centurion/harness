// Input types that hold no typed text, so the browser has nothing to complete in them.
const NON_TEXT_INPUTS = new Set(["checkbox", "radio", "range", "button", "submit"]);

function isTextField(el: Element): el is HTMLInputElement | HTMLTextAreaElement {
  return el instanceof HTMLTextAreaElement || (el instanceof HTMLInputElement && !NON_TEXT_INPUTS.has(el.type));
}

function switchOffSuggestions(el: Element) {
  if (!isTextField(el)) return;
  el.setAttribute("autocomplete", "off");
  el.setAttribute("autocorrect", "off");
}

// Turns off the browser's autofill and WebKit's suggestion bar on every text field in the page, those drawn later
// included: each field already there now, each one that gets focus (when WebKit decides whether to offer
// suggestions), and each one added to the page. Spell checking is left to the field.
export function noAutocomplete(root: Document = document) {
  root.querySelectorAll("input, textarea").forEach(switchOffSuggestions);
  root.addEventListener("focusin", (e) => e.target instanceof Element && switchOffSuggestions(e.target), true);
  new MutationObserver((records) =>
    records.forEach((r) =>
      r.addedNodes.forEach((n) => {
        if (!(n instanceof Element)) return;
        switchOffSuggestions(n);
        n.querySelectorAll("input, textarea").forEach(switchOffSuggestions);
      }),
    ),
  ).observe(root.body, { childList: true, subtree: true });
}
