import { useEffect, useState } from "react";

// The wave's timing: each letter's lightening lasts WAVE_MS (as .wave span in styles.css) and
// starts WAVE_STEP after the one before.
const WAVE_MS = 300;
const WAVE_STEP = 25;

// A group heading's words, each letter lightening in turn; give it a new key to play the wave again.
export function HeadingWave({ text }: { text: string }) {
  return (
    <span className="wave" aria-hidden="true">
      {[...text].map((c, i) => (
        <span key={i} style={{ animationDelay: `${i * WAVE_STEP}ms` }}>
          {c}
        </span>
      ))}
    </span>
  );
}

// Whether a fetch is still `busy` 2 s after the wave of `text` it started has ended, so a spinner should show.
// Collapsed (`shut`), never.
export function useSlowFetch(fetches: number, busy: boolean, shut: boolean, text: string) {
  const [slow, setSlow] = useState(false);
  useEffect(() => {
    setSlow(false);
    if (shut || !busy) return;
    const timer = setTimeout(() => setSlow(true), WAVE_MS + WAVE_STEP * (text.length - 1) + 2000);
    return () => clearTimeout(timer);
  }, [fetches, busy, shut, text]);
  return slow;
}
