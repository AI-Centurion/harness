const COOLDOWN_MS = 10_000;

// Limits one kind of sound to one every 10 seconds. `ask` plays it now when no cooldown runs, and starts one. During a
// cooldown it holds the request; the cooldown's end plays what is held as one sound (the most `times` asked for) and
// starts the next cooldown, or ends silently when nothing is held.
export function makeSoundCooldown(play: (times: 1 | 2) => void) {
  // While a cooldown runs, `timer` is set and `held` is the most `times` asked for since it began (0: none).
  let timer: ReturnType<typeof setTimeout> | undefined;
  let held: 0 | 1 | 2 = 0;
  const playAndWait = (times: 1 | 2) => {
    play(times);
    timer = setTimeout(() => {
      timer = undefined;
      if (held === 0) return;
      const next = held;
      held = 0;
      playAndWait(next);
    }, COOLDOWN_MS);
  };
  const dropHeld = () => {
    held = 0;
  };
  return {
    ask: (times: 1 | 2) => {
      if (timer === undefined) playAndWait(times);
      else held = Math.max(held, times) as 1 | 2;
    },
    dropHeld,
    reset: () => {
      clearTimeout(timer);
      timer = undefined;
      dropHeld();
    },
  };
}
