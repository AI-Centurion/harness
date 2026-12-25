import { useEffect, useRef } from "react";
import type { View } from "../util";
import { makeSoundCooldown } from "./soundCooldown";
import { startChime, startKnock } from "./sounds";

let context: AudioContext | undefined;
// Settings' "Sound when something needs you"; set from get_settings when the app loads and after each save.
let chimesOn = true;

// Each has its own cooldown, so a chat's knock never holds back or replaces a chime.
const chimes = makeSoundCooldown((times) => void playChime(times));
const knocks = makeSoundCooldown(() => void playKnock());

// No sound for the first QUIET_MS after the app starts (this module loads once, at launch): things that show up while
// the app loads are not new. They are still recorded as seen, so they stay silent after the quiet start too.
const QUIET_MS = 15_000;
let quietUntil = Date.now() + QUIET_MS;

export function setChimesOn(on: boolean) {
  chimesOn = on;
  if (on) return;
  chimes.dropHeld();
  knocks.dropHeld();
}

// For tests: ends any cooldown, forgets what is held and ends the quiet start.
export function resetChimesForTest() {
  chimes.reset();
  knocks.reset();
  quietUntil = 0;
}

// For tests: begins a quiet start of QUIET_MS from now, as at launch.
export function startQuietForTest() {
  quietUntil = Date.now() + QUIET_MS;
}

// Never throws; a blocked or missing audio device is silent.
async function play(start: (ctx: AudioContext) => void) {
  if (!chimesOn) return;
  try {
    context ??= new AudioContext();
    await context.resume();
    start(context);
  } catch {
    // Sound is a courtesy; nothing to do when it cannot play.
  }
}

export const playChime = (times: 1 | 2) => play((ctx) => startChime(ctx, times));
const playKnock = () => play(startKnock);

// The key of one red thing in project `projectId`: a queue item by its id, a pull request by its folder and number, a
// session's question by the session. Nothing else goes in, so a poll that changes a pull request's other fields keeps
// its key.
export function chimeKey(projectId: string, target: View | number): string {
  if (typeof target === "number") return [projectId, "item", target].join("\n");
  if (target.pr !== undefined) return [projectId, "pr", target.cwd, target.pr].join("\n");
  return [projectId, "session", target.session].join("\n");
}

// Calls `onNew` with which of `lists` got a key not seen since the app opened: a key that drops out for a poll (a pull
// request list switching source, checks running again) and comes back is not new. The first run and every run in the
// first 15 seconds after launch only record what they see, so opening the app is silent and what was already showing
// never sounds later.
function useNewKeys(lists: string[][], onNew: (isNew: boolean[]) => void) {
  const seen = useRef<Set<string>[] | null>(null);
  useEffect(() => {
    const first = !seen.current;
    const ever = (seen.current ??= lists.map(() => new Set()));
    const isNew = lists.map((keys, i) => markSeen(ever[i], keys));
    if (first || !chimesOn || Date.now() < quietUntil) return;
    onNew(isNew);
  }, [JSON.stringify(lists)]);
}

// Chimes once when a red key appears and twice when a project becomes blocked (both: only twice), at most every 10
// seconds: what appears sooner is held and plays as one chime.
export function useChimes(red: string[], blocked: string[]) {
  useNewKeys([red, blocked], ([redIsNew, blockedIsNew]) => {
    if (blockedIsNew) chimes.ask(2);
    else if (redIsNew) chimes.ask(1);
  });
}

// Knocks once when a chat key appears, at most every 10 seconds.
export function useKnock(chatKeys: string[]) {
  useNewKeys([chatKeys], ([isNew]) => {
    if (isNew) knocks.ask(1);
  });
}

// Adds `keys` to `seen`; true when any of them was not in it.
function markSeen(seen: Set<string>, keys: string[]): boolean {
  const before = seen.size;
  keys.forEach((k) => seen.add(k));
  return seen.size > before;
}
