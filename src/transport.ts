// The one way the UI reaches the back end. In the desktop app that is Tauri. In a browser (a phone or an invited
// person, on the relay's page) it is the Noise tunnel to the Mac the loader opened (src/transport/macLink.ts).
import { Channel as TauriChannel, invoke as tauriInvoke } from "@tauri-apps/api/core";
import { context, errorText, record, secs, setVersion, startLog } from "./connlog";
import { abortable, asResponse, link, openLink, stopOpening, type Stream } from "./transport/macLink";

export const isRemote = !("__TAURI_INTERNALS__" in window);

// Set once the phone's welcome steps (App.tsx) are done; the loader clears it when a pairing link is opened again
// (relay/loader/loader.js), so they show once more.
export const WELCOME_KEY = "phoneWelcomeDone";

export const UNREACHABLE = "Cannot reach the Mac. Check that it is on and connected, and that Harness is open there.";

// Holds what the terminal stream receives; same shape as Tauri's Channel for the code that uses it.
class RemoteChannel<T> {
  onmessage: (message: T) => void = () => {};
}

export const Channel = (isRemote ? RemoteChannel : TauriChannel) as typeof TauriChannel;

// Whether the Mac answered the last connection check; src/Offline.tsx covers the app while it did not.
let reachable = true;
// A terminal that had been open a while ended, or the tunnel was opened again: the page reloads to reopen its
// terminals once the Mac answers.
let stale = false;
// A sign the Mac may be gone (a failed check or command, a terminal ending): the bar at the top of the page
// (src/Offline.tsx) turns red, and once it has been red for 10 seconds while the page is visible, the Mac is lost.
let trouble = false;
// The Mac said it is installing an update, or this phone asked it to: when it then stops answering, src/Offline.tsx
// says it is restarting, for up to a minute, in place of "Can't connect".
let updating = false;
let restarting = false;
const listeners = new Set<() => void>();
export const connection = {
  reachable: () => reachable,
  restarting: () => restarting,
  trouble: () => trouble,
  subscribe(listener: () => void) {
    listeners.add(listener);
    return () => void listeners.delete(listener);
  },
};

// A ping through the tunnel, opening a new tunnel first when the last one closed. An answer means the Mac's app
// answered; the Mac refusing a new tunnel means this browser was removed there, and the reload shows the loader's
// message. No tunnel, or no answer within 4 seconds, is a failure, retried every 2 seconds. The Mac cannot be reached
// once the bar has been red for 10 seconds without a good check, counted only while the page is visible, as a phone's
// network can stop for a few seconds when it wakes.
let checking: Promise<void> | null = null;
// When the current run of failed checks began, and when the last one failed; 0 after a success.
let failingSince = 0;
let lastFailure = 0;
let retry: ReturnType<typeof setTimeout> | undefined;
// For the connection log (src/connlog.ts) only: failed checks in this run, good checks since the last failure, the
// last good check, and when each command still waiting was sent.
let failed = 0;
let goodSinceFailure = 0;
let lastOk = 0;
const waiting = new Set<{ at: number }>();
function state() {
  const now = Date.now();
  const oldest = Math.min(...[...waiting].map((c) => c.at));
  return context(waiting.size, waiting.size ? now - oldest : undefined, lastOk ? now - lastOk : undefined);
}
// Ends the 10 seconds of red: the Mac cannot be reached.
let red: ReturnType<typeof setTimeout> | undefined;
function setTrouble(reason: string | null) {
  if (!reachable || !reason === !trouble) return;
  trouble = !!reason;
  record(reason ? "bar red" : "bar green", reason ?? "a check succeeded");
  armRed(trouble && !document.hidden);
  listeners.forEach((l) => l());
}
// Stops the 10 seconds of red, and starts them again when `start` is true.
function armRed(start: boolean) {
  clearTimeout(red);
  if (start) red = setTimeout(lost, 10_000);
}
function lost() {
  reachable = false;
  record("unreachable", `red for 10 s, ${failed} failed checks over ${secs(Date.now() - failingSince)}; cancelling ${waiting.size} waiting commands`, {
    since: failingSince,
    ctx: state(),
  });
  calls.abort();
  if (updating) {
    restarting = true;
    record("Mac restarting to update", "it was installing an update when it stopped answering; Can't connect shows if it is not back within 60 s");
    setTimeout(() => (record("Mac not back", "60 s after it began restarting to update"), (restarting = false), listeners.forEach((l) => l())), 60_000);
  }
  listeners.forEach((l) => l());
}
function reload(reason: string) {
  record("reload", reason);
  location.reload();
}
// Commands still waiting for an answer. Losing the Mac cancels them; the page reloads when it is back, so none is
// retried. Becoming visible cancels them too, and a new controller takes over.
let calls = new AbortController();
// When the page last became visible: a check started before that rode the connection the background may have killed,
// so its result is ignored.
let shownAt = 0;
// Resolves while the page is visible, once the check made on becoming visible has answered; resolved only while
// visible. Hidden again before that check answers, the page keeps the same promise, so the polls waiting on it wait on.
let show: (() => void) | null = null;
let visible = Promise.resolve();
function hide() {
  if (!show) visible = new Promise((r) => (show = r));
}
if (document.hidden) hide();
// On the Mac it resolves once the window is visible: a hidden window does not poll GitHub.
export const shown = () => (isRemote ? visible : macShown());
function macShown() {
  return new Promise<void>((resolve) => {
    if (!document.hidden) return resolve();
    const seen = () => document.hidden || (document.removeEventListener("visibilitychange", seen), resolve());
    document.addEventListener("visibilitychange", seen);
  });
}
// trigger: what asked for the check, for the connection log.
export function checkConnection(trigger = "other"): Promise<void> {
  return (checking ??= (async () => {
    const start = Date.now();
    const { up, fail, refused } = await probeMac();
    if (refused) return reload("the Mac did not let this browser in again");
    if (start < shownAt) return;
    checking = null;
    const now = Date.now();
    return up ? notePassedCheck(now, start, trigger) : noteFailedCheck(now, start, trigger, fail);
  })());
}
async function probeMac(): Promise<{ up: boolean; fail: string; refused?: boolean }> {
  const timeout = AbortSignal.timeout(4000);
  try {
    const { link, replaced } = await abortable(openLink(), timeout);
    // The terminals were on the tunnel that closed.
    if (replaced && terms.size) stale = true;
    const { header } = await abortable(link.request({ op: "ping" }), timeout);
    return { up: header.status === 200, fail: `status ${header.status}` };
  } catch (e) {
    if ((e as { asking?: boolean })?.asking !== undefined) return { up: false, fail: "refused", refused: true };
    return { up: false, fail: timeout.aborted ? "timeout after 4 s" : `no answer (${errorText(e)})` };
  }
}
function notePassedCheck(now: number, start: number, trigger: string) {
  if (lastFailure) record("check ok", `after ${failed} failed checks over ${secs(now - failingSince)}; took ${now - start} ms (${trigger})`);
  lastOk = now;
  goodSinceFailure++;
  // Back after a failure: a reload reopens every terminal and refetches everything; the selection is saved.
  if (!reachable || stale) return reload(!reachable ? "the Mac answered again" : "a terminal had ended and the Mac answers");
  lastFailure = 0;
  setTrouble(null);
}
function noteFailedCheck(now: number, start: number, trigger: string, fail: string) {
  // Longer than a retry and a check, or the page was shown since: the phone slept or the page was hidden, so this
  // run starts again.
  if (now - lastFailure > 10_000 || lastFailure < shownAt) {
    failingSince = now;
    failed = 0;
  }
  lastFailure = now;
  failed++;
  // While the screen shows, checks fail every 5 seconds: after the first 10, one in 12 (a minute apart) is enough.
  if (reachable || failed <= 10 || failed % 12 === 0)
    record("check failed", `${fail}, took ${now - start} ms (${trigger}); failure ${failed} of this run, ${goodSinceFailure} good checks before it`, {
      fail,
      ctx: state(),
    });
  goodSinceFailure = 0;
  if (!reachable) return;
  setTrouble(`a check failed: ${fail}`);
  clearTimeout(retry);
  retry = setTimeout(() => document.hidden || checkConnection("retry timer"), 2000);
}

function handleVisibilityChange() {
  // A check while hidden can fail because the phone cut a background app's network: hidden time does not count.
  if (document.hidden) return pausePolls();
  record("visible");
  armRed(trouble && reachable);
  cancelWaitingCommands();
  // Only failures from now on count towards "Can't connect".
  shownAt = Date.now();
  pingTerminals();
  checking = null;
  // A try from before may wait on a connection the background killed.
  stopOpening();
  checkConnection("became visible").finally(resumePolls);
}
function pausePolls() {
  record("hidden", "polls paused");
  clearTimeout(red);
  hide();
}
// A phone's network can die in the background, and a terminal ending says it did: commands sent before
// now may never be answered, and they hold the connections the check needs. The page reloads once the Mac answers,
// so cancelling them loses nothing; otherwise they may still be answered, a user's action among them.
function cancelWaitingCommands() {
  if (!(reachable && stale && waiting.size)) return;
  record("commands cancelled", `${waiting.size} still waiting when the page became visible`, { ctx: state() });
  calls.abort();
  calls = new AbortController();
}
function resumePolls() {
  // Hidden again before the check answered: the next "visible" lets the polls go.
  if (document.hidden || !show) return;
  record("polls resumed");
  show();
  show = null;
}

if (isRemote) {
  startLog();
  // Not while hidden, so a phone in a pocket does not wake its radio every 5 seconds; checked at once when shown.
  setInterval(() => document.hidden || checkConnection("interval"), 5000);
  document.addEventListener("visibilitychange", handleVisibilityChange);
  window.addEventListener("online", () => (record("online event"), checkConnection("online event")));
  window.addEventListener("offline", () => record("offline event"));
  window.addEventListener("pageshow", (e) => e.persisted && record("pageshow", "restored from the back-forward cache"));
}

// `args` is bytes for save_attachment, sent as the body as Tauri sends them to the window.
async function call<T>(cmd: string, args: Record<string, unknown> | Uint8Array<ArrayBuffer>): Promise<T> {
  let res: Response;
  const sent = { at: Date.now() };
  const { signal } = calls;
  waiting.add(sent);
  if (cmd === "restart_to_update" || cmd === "restart_app") updating = true;
  try {
    res = await postCommand(cmd, args, signal);
  } catch (e) {
    waiting.delete(sent);
    noteFailedCommand(cmd, e, sent, signal);
    throw UNREACHABLE;
  }
  noteCommandStatus(cmd, res, sent);
  const text = await res.text().finally(() => waiting.delete(sent));
  const value = text ? JSON.parse(text) : null;
  if (!res.ok) throw value;
  noteUpdate(cmd, value);
  return value as T;
}
async function postCommand(cmd: string, args: Record<string, unknown> | Uint8Array<ArrayBuffer>, signal: AbortSignal) {
  const raw = args instanceof Uint8Array;
  const header = raw ? { op: "attach" } : { op: "call", cmd };
  const body = raw ? args : new TextEncoder().encode(JSON.stringify(args));
  return asResponse(await abortable(link().request(header, body), signal));
}
function noteFailedCommand(cmd: string, e: unknown, sent: { at: number }, signal: AbortSignal) {
  // Cancelled all at once, when the Mac is lost or the page becomes visible; their own entry counts them.
  if (!signal.aborted) {
    record("command failed", `${cmd}: ${errorText(e)} after ${Date.now() - sent.at} ms`);
    setTrouble("a command failed");
  }
  checkConnection("failed command");
}
function noteCommandStatus(cmd: string, res: Response, sent: { at: number }) {
  if (res.status < 500) return;
  record("command failed", `${cmd}: HTTP ${res.status} after ${Date.now() - sent.at} ms`);
  checkConnection("failed command");
}
function noteUpdate(cmd: string, value: any) {
  if (cmd !== "update_status") return;
  setVersion(value?.version);
  updating = ["updating", "restarting"].includes(value?.status?.state);
}

// Opens on the phone, as the desktop app opens links in the Mac's browser; anything but http(s) is refused there too.
// A blank tab first, so its opener is cleared before the other site loads in it.
function openHere(url: string, tab?: Window | null) {
  if (!/^https?:\/\//.test(url)) throw `not an http(s) link: ${url}`;
  if (tab === undefined) tab = window.open("", "_blank");
  // Blocked as a pop-up, as when the tap was followed by a wait (a pull request link in a terminal): go there in this tab.
  if (!tab) return void (location.href = url);
  tab.opener = null;
  tab.location.href = url;
}

// Open terminals by the id the UI gave the terminal: the stream, whether the Mac opened it, and what it was opened
// with, to open it again.
type Term = { stream: Stream; open: boolean; session: string; rows: number; cols: number; output: RemoteChannel<ArrayBuffer> };
const terms = new Map<string, Term>();
// Input typed into a terminal while its stream is being pinged or reopened, sent in order once it answers.
const held = new Map<string, object[]>();

function send(id: unknown, message: object) {
  const h = held.get(id as string);
  if (h) return void h.push(message);
  const t = terms.get(id as string);
  // Input before the terminal has opened is dropped, as the desktop app drops it for a terminal it does not know yet.
  if (t?.open) t.stream.send(message);
}

function flush(id: string) {
  const h = held.get(id) ?? [];
  held.delete(id);
  const t = terms.get(id);
  if (t?.open) h.forEach((m) => t.stream.send(m));
}

// After the phone sleeps or the page is hidden, the tunnel can look open while its connection is gone: input sent on
// it vanishes and nothing says it closed. Each terminal is pinged on becoming visible; one that does not answer within
// 4 seconds is replaced by a new stream to the same tmux session, which redraws the screen (a new tmux client), and the
// input typed meanwhile is sent on it. If the new stream cannot open either, the bar turns red and the page reloads
// once the Mac answers.
function pingTerminals() {
  for (const [id, t] of terms) {
    if (!t.open || held.has(id)) continue;
    const h: object[] = [];
    held.set(id, h);
    t.stream.send({ ping: true });
    const at = Date.now();
    setTimeout(() => {
      if (held.get(id) !== h) return; // answered, or the terminal closed
      // Hidden again before the answer could come: the next "visible" pings again.
      if (document.hidden || shownAt > at) return flush(id);
      drop(t);
      reopen(id, t);
    }, 4000);
  }
}

// Ends the terminal's stream without the record and checks its ending makes.
function drop(t: Term) {
  const old = t.stream;
  t.open = false;
  t.stream = { send() {}, end() {} };
  old.end();
}

async function reopen(id: string, t: Term) {
  try {
    await Promise.race([connect(id, t), new Promise((_, reject) => setTimeout(reject, 4000))]);
    if (terms.get(id) !== t) return void t.stream.end(); // closed by close_terminal meanwhile
    record("terminal not answering, reopened", `no answer to a ping within 4 s; ${held.get(id)?.length ?? 0} inputs typed meanwhile sent`);
    flush(id);
  } catch {
    abandonStream(id, t);
  }
}
function abandonStream(id: string, t: Term) {
  if (terms.get(id) !== t) return;
  record("terminal not answering, could not reopen", "no answer to a ping within 4 s, and a new stream did not open within 4 s");
  drop(t);
  stale = true;
  setTrouble("a terminal stopped answering");
  checkConnection("terminal not answering");
}

// Opens a stream for the terminal and makes it the terminal's stream; resolves once the Mac has opened the terminal.
function connect(id: string, t: Term): Promise<void> {
  return new Promise((resolve, reject) => {
    let opened = 0;
    const onMessage = (header: Record<string, unknown>, body: Uint8Array) => {
      if (header.pong) return flush(id);
      if (opened) return t.output.onmessage(body.slice().buffer);
      if (header.error) return reject(header.error);
      opened = Date.now();
      t.open = true;
      resolve();
    };
    const onEnd = () => {
      // Does nothing once the terminal has opened.
      reject(UNREACHABLE);
      noteEndedStream(id, stream, opened);
    };
    const header = { op: "terminal", session: t.session, rows: t.rows, cols: t.cols };
    t.open = false;
    const stream: Stream = link().stream(header, undefined, onMessage, onEnd);
    t.stream = stream;
  });
}
function noteEndedStream(id: string, stream: Stream, opened: number) {
  const t = terms.get(id);
  if (t?.stream !== stream) return; // closed by close_terminal, or replaced
  t.open = false;
  record("terminal ended", opened ? `open for ${secs(Date.now() - opened)}` : "before it opened");
  // Open over 10 seconds, so a terminal that closes as soon as it opens cannot reload the page in a loop.
  if (opened && Date.now() - opened > 10_000) stale = true;
  setTrouble("a terminal ended");
  checkConnection("terminal ended");
}

function openTerminal(args: Record<string, unknown>): Promise<void> {
  const { id, session, rows, cols } = args as { id: string; session: string; rows: number; cols: number };
  const t = { open: false, session, rows, cols, output: args.onOutput as unknown as RemoteChannel<ArrayBuffer> } as Term;
  terms.set(id, t);
  return connect(id, t);
}

// For commands the app repeats on a timer, never for what the user does: none is sent while the page is hidden, the
// first goes once it is visible again, and one already waiting for the same command and arguments is shared, so
// unanswered polls do not pile up behind a stalled connection.
const polls = new Map<string, Promise<unknown>>();
export function poll<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  if (!isRemote) return tauriInvoke<T>(cmd, args);
  const key = cmd + JSON.stringify(args);
  if (!polls.has(key))
    polls.set(
      key,
      (async () => {
        while (document.hidden) await visible;
        return call<T>(cmd, args);
      })().finally(() => polls.delete(key)),
    );
  return polls.get(key) as Promise<T>;
}

const openPullRequest = (args: Record<string, unknown>) => openOnceKnown("pull_request_url", args);
// Opens the address the Mac answers `cmd` with.
async function openOnceKnown(cmd: string, args: Record<string, unknown>) {
  // Opened before the wait, while the tap still counts, or the phone's browser blocks it as a pop-up.
  const tab = window.open("", "_blank");
  try {
    return openHere(await call<string>(cmd, args), tab);
  } catch (e) {
    tab?.close();
    throw e;
  }
}
// On a phone, at an address of the server's own that the Mac gives this phone (src-tauri/src/remote/phone_servers.rs).
const openServer = (args: Record<string, unknown>) => openOnceKnown("server_page_link", args);
function resizeTerminal(args: Record<string, unknown>) {
  // Kept, so a reopened stream opens at the current size.
  const t = terms.get(args.id as string);
  if (t) {
    t.rows = args.rows as number;
    t.cols = args.cols as number;
  }
  return send(args.id, { rows: args.rows, cols: args.cols });
}
function closeTerminal(args: Record<string, unknown>) {
  const t = terms.get(args.id as string);
  terms.delete(args.id as string);
  t?.stream.end();
  held.delete(args.id as string);
}
// Commands the phone handles itself; every other command goes to the Mac.
const phoneCommands: Record<string, (args: Record<string, unknown>) => unknown> = {
  open_url: (args) => openHere(args.url as string),
  open_pull_request: openPullRequest,
  open_server: openServer,
  open_terminal: openTerminal,
  write_terminal: (args) => send(args.id, { data: args.data }),
  resize_terminal: resizeTerminal,
  close_terminal: closeTerminal,
};

async function remoteInvoke<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  if (args instanceof Uint8Array) return call<T>(cmd, args as Uint8Array<ArrayBuffer>);
  // hasOwn, so a command named like an Object prototype key ("toString") still goes to the Mac.
  if (Object.hasOwn(phoneCommands, cmd)) return (await phoneCommands[cmd](args)) as T;
  return call<T>(cmd, args);
}

export const invoke = isRemote ? (remoteInvoke as typeof tauriInvoke) : tauriInvoke;
