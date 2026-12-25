import { applyDetails } from "./openDetails";
import { forgetSentCursor, sendPointer } from "./pointers";
import { presentThisScreen, sendView } from "./publish";
import { listenToScreenInput } from "./screenInput";
import { applyScroll } from "./scroll";
import { followSession, isFollowing, isPresenting, subscribeFollow } from "./session";

const SEND_MS = 100;
// Often enough to catch rows that loaded late and lists the page scrolled on its own.
const MATCH_MS = 250;

let timers: ReturnType<typeof setInterval>[] = [];
let page = 0;

function sendChanges() {
  if (isPresenting()) sendView();
  const { page: shown, pageNumber } = followSession();
  if (!isPresenting() && !shown) return;
  if (pageNumber !== page) forgetSentCursor();
  page = pageNumber;
  sendPointer();
}

function matchPresenter() {
  const { page: shown, states } = followSession();
  if (!shown) return;
  applyDetails(states);
  applyScroll(states);
}

function onChange() {
  const active = isPresenting() || isFollowing();
  if (active && !timers.length) {
    forgetSentCursor();
    timers = [setInterval(sendChanges, SEND_MS), setInterval(matchPresenter, MATCH_MS)];
  } else if (!active) {
    timers.forEach(clearInterval);
    timers = [];
  }
  // Once the page has drawn what changed.
  if (isFollowing()) requestAnimationFrame(matchPresenter);
}

// Runs once for the window, before the app draws.
export function startFollow() {
  listenToScreenInput();
  subscribeFollow(onChange);
}

export const followMe = presentThisScreen;
