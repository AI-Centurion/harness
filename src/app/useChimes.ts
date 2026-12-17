import { useEffect, useRef } from "react";
import type { View } from "../util";

const FIRST_HZ = 880;
const SECOND_HZ = 1175;
const SECOND_DELAY_S = 0.18;
const PEAK_GAIN = 0.08;
const RISE_S = 0.01;
const FADE_S = 0.3;

let context: AudioContext | undefined;
// Settings' "Play a sound when something needs you"; set from get_settings when the app loads and after each save.
let chimesOn = true;

const COOLDOWN_MS = 10_000;
// While a cooldown runs, `timer` is set and `held` is the loudest chime asked for since it began (0: none).
let timer: ReturnType<typeof setTimeout> | undefined;
let held: 0 | 1 | 2 = 0;

// No chime for the first QUIET_MS after the app starts (this module loads once, at launch): red things that show up
// while the app loads are not new. They are still recorded as seen, so they stay silent after the quiet start too.
const QUIET_MS = 15_000;
let quietUntil = Date.now() + QUIET_MS;

export function setChimesOn(on: boolean) {
  chimesOn = on;
  if (!on) held = 0;
}

// Plays `times` now when no cooldown runs, and starts one. During a cooldown it holds the request; the cooldown's end
// plays what is held as one chime and starts the next cooldown, or ends silently when nothing is held.
function chime(times: 1 | 2) {
  if (!chimesOn) return;
  if (timer !== undefined) {
    held = Math.max(held, times) as 1 | 2;
    return;
  }
  void playChime(times);
  startCooldown();
}

function startCooldown() {
  timer = setTimeout(() => {
    timer = undefined;
    if (held === 0 || !chimesOn) return;
    const times = held;
    held = 0;
    void playChime(times);
    startCooldown();
  }, COOLDOWN_MS);
}

// For tests: ends any cooldown, forgets what is held and ends the quiet start.
export function resetChimesForTest() {
  clearTimeout(timer);
  timer = undefined;
  held = 0;
  quietUntil = 0;
}

// For tests: begins a quiet start of QUIET_MS from now, as at launch.
export function startQuietForTest() {
  quietUntil = Date.now() + QUIET_MS;
}

function tone(ctx: AudioContext, hz: number, at: number) {
  const osc = ctx.createOscillator();
  const gain = ctx.createGain();
  osc.type = "sine";
  osc.frequency.value = hz;
  gain.gain.setValueAtTime(0, at);
  gain.gain.linearRampToValueAtTime(PEAK_GAIN, at + RISE_S);
  gain.gain.linearRampToValueAtTime(0, at + RISE_S + FADE_S);
  osc.connect(gain).connect(ctx.destination);
  osc.start(at);
  osc.stop(at + RISE_S + FADE_S);
}

// A soft chime: one tone, or two with the second a step higher. Never throws; a blocked or missing audio device is silent.
export async function playChime(times: 1 | 2) {
  if (!chimesOn) return;
  try {
    context ??= new AudioContext();
    await context.resume();
    const now = context.currentTime;
    tone(context, FIRST_HZ, now);
    if (times === 2) tone(context, SECOND_HZ, now + SECOND_DELAY_S);
  } catch {
    // Sound is a courtesy; nothing to do when it cannot play.
  }
}

// The key of one red thing in project `projectId`: a queue item by its id, a pull request by its folder and number, a
// session's question by the session. Nothing else goes in, so a poll that changes a pull request's other fields keeps
// its key.
export function chimeKey(projectId: string, target: View | number): string {
  if (typeof target === "number") return [projectId, "item", target].join("\n");
  if (target.pr !== undefined) return [projectId, "pr", target.cwd, target.pr].join("\n");
  return [projectId, "session", target.session].join("\n");
}

// Chimes once when a red key appears and twice when a project becomes blocked (both: only twice), each only the first
// time it is seen since the app opened: a key that drops out for a poll (a pull request list switching source, checks
// running again) and comes back stays silent. The first run and every run in the first 15 seconds after launch only
// record what they see, so opening the app is silent and what was already showing never chimes later.
// The first new thing chimes at once and starts a 10 second cooldown; what appears during it is held and plays as one
// chime when it ends (two tones if any held thing was a project becoming blocked), which starts the next cooldown.
export function useChimes(red: string[], blocked: string[]) {
  const seen = useRef<{ red: Set<string>; blocked: Set<string> } | null>(null);
  useEffect(() => {
    const first = !seen.current;
    const ever = (seen.current ??= { red: new Set(), blocked: new Set() });
    const blockedIsNew = markSeen(ever.blocked, blocked);
    const redIsNew = markSeen(ever.red, red);
    if (first || Date.now() < quietUntil) return;
    if (blockedIsNew) chime(2);
    else if (redIsNew) chime(1);
  }, [JSON.stringify([red, blocked])]);
}

// Adds `keys` to `seen`; true when any of them was not in it.
function markSeen(seen: Set<string>, keys: string[]): boolean {
  const before = seen.size;
  keys.forEach((k) => seen.add(k));
  return seen.size > before;
}
