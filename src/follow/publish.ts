// Sends what the presenter's window shows: the whole page when it changes, else only the parts that did.
import { type Page, type ScreenState } from "./messages";
import { detailsStates } from "./openDetails";
import { scrollStates } from "./scroll";
import { followSession, send, setPageNumber } from "./session";
import { statesOnScreen } from "./screenStates";

let page: Page = { project: null, view: null, brief: null, showBrief: false, archived: null };
export const setPage = (shown: Page) => void (page = shown);

let sentPage = "";
let sent = new Map<string, string>();

const statesNow = () => new Map<string, ScreenState>([...statesOnScreen(), ...detailsStates(), ...scrollStates()]);

export function presentThisScreen() {
  sentPage = "";
  sent = new Map();
  sendView("present");
}

// Nothing is sent while nothing changed, as invited people's messages count against the relay's daily limit.
export function sendView(op: "present" | "view" = "view") {
  const nowPage = JSON.stringify(page);
  const newPage = nowPage !== sentPage;
  if (newPage) {
    sentPage = nowPage;
    // Each state goes again with the page, and one gone with the old page is still taken out below.
    for (const key of sent.keys()) sent.set(key, "");
    setPageNumber(followSession().pageNumber + 1);
  }
  const states: Record<string, ScreenState> = {};
  const now = statesNow();
  for (const [key, state] of now) {
    const text = JSON.stringify(state);
    if (sent.get(key) !== text) states[key] = state;
    sent.set(key, text);
  }
  for (const key of sent.keys()) {
    if (now.has(key)) continue;
    states[key] = { value: null };
    sent.delete(key);
  }
  if (newPage || Object.keys(states).length) send({ op, view: { page_number: followSession().pageNumber, ...(newPage && { page }), states } });
}
