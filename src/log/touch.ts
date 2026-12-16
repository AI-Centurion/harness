// On a touch screen Return adds a line, as in the Conversation box, and the Send button sends.
export const touch = matchMedia("(pointer: coarse)").matches;

// Set on focus so it covers every field, including ones added later; no field has to remember the setting.
document.addEventListener(
  "focusin",
  (e) => {
    const t = e.target;
    if (!(t instanceof HTMLTextAreaElement || (t instanceof HTMLInputElement && t.matches(":not([type]), [type=text], [type=search], [type=url], [type=email], [type=password]")))) return;
    t.setAttribute("autocapitalize", "off");
    if (!touch) {
      t.spellcheck = false;
      t.setAttribute("autocorrect", "off");
    }
  },
  true,
);
