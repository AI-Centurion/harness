// What the mouse, touch and keyboard do while following or drawing: a follower's screen is read-only, and presses on
// it draw. What is marked `data-follow-allowed` (the chat's message box, the follow buttons) works as always, and so
// does a dialog this person has open themselves.
import { endLine, extendLine, moveCursor, startLine } from "./pointers";
import { followSession, isFollowing, isPresenting, subscribeFollow } from "./session";

const PRESSES = ["pointerdown", "pointerup", "mousedown", "mouseup", "click", "dblclick", "auxclick", "contextmenu", "dragstart", "selectstart", "touchstart", "touchmove", "touchend"];
const KEYS = ["keydown", "keyup", "paste", "cut", "beforeinput", "dragover", "drop"];
// App.tsx's shortcuts, which open dialogs and the find bar.
const APP_SHORTCUTS = [",", "n", "t", "f"];

const drawsOnPress = () => isFollowing() || (isPresenting() && followSession().drawing);
const inside = (e: Event | FocusEvent, selector: string) => e.target instanceof Element && !!e.target.closest(selector);
const allowed = (e: Event) => inside(e, "[data-follow-allowed], dialog:not([data-followed])");
const scrollsChat = (e: Event) => (e.type === "wheel" || e.type.startsWith("touch")) && inside(e, ".chat-messages");

function stop(e: Event) {
  e.stopImmediatePropagation();
  if (e.cancelable) e.preventDefault();
}

function onPress(e: Event) {
  if (!drawsOnPress() || allowed(e) || scrollsChat(e)) return;
  stop(e);
  if (e.type !== "pointerdown") return;
  const { clientX, clientY, button, isPrimary } = e as PointerEvent;
  if (!button && isPrimary !== false) startLine(clientX, clientY);
}

function onWheel(e: Event) {
  if (isFollowing() && !allowed(e) && !scrollsChat(e)) stop(e);
}

function onKey(e: Event) {
  if (!isFollowing()) return;
  const { key = "", metaKey, ctrlKey } = e as KeyboardEvent;
  const shortcut = metaKey || ctrlKey;
  if (key === "Escape" ? !inside(e, "dialog") : shortcut && APP_SHORTCUTS.includes(key.toLowerCase())) return stop(e);
  if (allowed(e)) return;
  // The computer's own shortcuts, such as copy or reload, still reach the window.
  if (shortcut) return e.stopImmediatePropagation();
  stop(e);
}

// Keeps the keyboard out of what is read-only: focus that a page change or the Tab key put there goes back.
function onFocus(e: FocusEvent) {
  if (!isFollowing() || allowed(e) || !(e.target instanceof HTMLElement)) return;
  const before = e.relatedTarget;
  if (before instanceof HTMLElement && before.closest("[data-follow-allowed]")) before.focus();
  else e.target.blur();
}

function onMove(e: PointerEvent) {
  if (!isFollowing() && !isPresenting()) return;
  // A finger points only while it is down.
  if (e.pointerType !== "touch" || e.buttons) moveCursor({ x: e.clientX, y: e.clientY });
  for (const at of e.getCoalescedEvents?.() ?? []) extendLine(at.clientX, at.clientY);
  extendLine(e.clientX, e.clientY);
}

function onRelease(e: PointerEvent) {
  endLine();
  if (e.pointerType === "touch") moveCursor(null);
}

function showMode() {
  const { classList } = document.documentElement;
  const starts = isFollowing() && !classList.contains("following");
  classList.toggle("following", isFollowing());
  classList.toggle("draws-on-press", drawsOnPress());
  if (!starts) return;
  getSelection()?.removeAllRanges();
  const focused = document.activeElement;
  if (focused instanceof HTMLElement && !focused.closest("[data-follow-allowed], dialog:not([data-followed])")) focused.blur();
}

// Before App.tsx and main.tsx add theirs, so these run first and can keep an event from them. Called once.
export function listenToScreenInput() {
  const early = { capture: true, passive: false };
  // Before the block below stops it for everyone else.
  addEventListener("pointerup", onRelease, early);
  addEventListener("pointercancel", onRelease, early);
  addEventListener("pointermove", onMove, early);
  document.documentElement.addEventListener("pointerleave", () => moveCursor(null));
  PRESSES.forEach((type) => addEventListener(type, onPress, early));
  addEventListener("wheel", onWheel, early);
  KEYS.forEach((type) => addEventListener(type, onKey, early));
  addEventListener("focusin", onFocus, early);
  subscribeFollow(showMode);
}
