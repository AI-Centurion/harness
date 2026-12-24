const copiedStyles = [
  "fontFamily", "fontSize", "fontWeight", "fontStyle", "fontVariant", "fontStretch", "letterSpacing",
  "wordSpacing", "lineHeight", "textTransform", "textIndent", "tabSize", "wordBreak", "overflowWrap",
  "paddingTop", "paddingRight", "paddingBottom", "paddingLeft", "boxSizing",
] as const;

/** Whether the caret is on the first row the user sees, counting rows made by wrapping. */
export function onTopLine(t: HTMLTextAreaElement): boolean {
  const caret = t.selectionStart;
  if (t.value.slice(0, caret).includes("\n")) return false;
  const style = getComputedStyle(t);
  const mirror = document.createElement("div");
  for (const name of copiedStyles) mirror.style[name] = style[name];
  const padding = parseFloat(style.paddingLeft) + parseFloat(style.paddingRight);
  Object.assign(mirror.style, {
    position: "absolute",
    visibility: "hidden",
    top: "0",
    left: "0",
    boxSizing: "content-box",
    width: `${t.clientWidth - padding}px`,
    padding: "0",
    whiteSpace: "pre-wrap",
  });
  const start = document.createElement("span");
  const marker = document.createElement("span");
  mirror.append(start, t.value.slice(0, caret), marker, t.value.slice(caret));
  document.body.append(mirror);
  try {
    return start.offsetTop === marker.offsetTop;
  } finally {
    mirror.remove();
  }
}
