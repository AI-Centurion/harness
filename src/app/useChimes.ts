import { useEffect, useRef } from "react";

const FIRST_HZ = 880;
const SECOND_HZ = 1175;
const SECOND_DELAY_S = 0.18;
const PEAK_GAIN = 0.08;
const RISE_S = 0.01;
const FADE_S = 0.3;

let context: AudioContext | undefined;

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

// Chimes once when a red key appears and twice when a project becomes blocked (both: only twice). The first run only
// records the sets, so opening the app is silent.
export function useChimes(red: string[], blocked: string[]) {
  const before = useRef<{ red: Set<string>; blocked: Set<string> } | null>(null);
  useEffect(() => {
    const prev = before.current;
    before.current = { red: new Set(red), blocked: new Set(blocked) };
    if (!prev) return;
    if (blocked.some((id) => !prev.blocked.has(id))) void playChime(2);
    else if (red.some((k) => !prev.red.has(k))) void playChime(1);
  }, [JSON.stringify([red, blocked])]);
}
