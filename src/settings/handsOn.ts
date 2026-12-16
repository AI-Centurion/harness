// Minutes (since the epoch) in which the Mac window had any mouse or keyboard input, kept for 24 hours across restarts.
// A run of such minutes with no pause longer than BREAK_GAP minutes is continuous use; BREAK_AFTER minutes of it opens
// the Take a break dialog. Closing that dialog starts the run again from there.
const HANDS_ON_KEY = "handsOnMinutes";
const BREAK_KEY = "breakTaken";
const BREAK_MINUTES_KEY = "breakMinutes"; // minutes in which "I took a break" was answered, kept 24 hours
const BREAK_SKIPS_KEY = "breakSkips"; // "I'm in the zone" answers in a row since the last "I took a break"
export const BREAK_GAP = 5;
export const BREAK_AFTER = 120;
export const handsOn = (() => {
  const minute = () => Math.floor(Date.now() / 60_000);
  let minutes: number[] = JSON.parse(localStorage.getItem(HANDS_ON_KEY) || "[]");
  let breakTaken = Number(localStorage.getItem(BREAK_KEY)) || 0;
  let breaks: number[] = JSON.parse(localStorage.getItem(BREAK_MINUTES_KEY) || "[]");
  let skips = Number(localStorage.getItem(BREAK_SKIPS_KEY)) || 0;
  const listeners = new Set<() => void>();
  return {
    subscribe: (l: () => void) => (listeners.add(l), () => void listeners.delete(l)),
    get: () => minutes,
    mark() {
      const now = minute();
      if (minutes[minutes.length - 1] === now) return;
      minutes = [...minutes.filter((m) => m > now - 1440), now];
      localStorage.setItem(HANDS_ON_KEY, JSON.stringify(minutes));
      listeners.forEach((l) => l());
    },
    // Minutes from the start of the current run of use to now; 0 once the last input is more than BREAK_GAP ago.
    run() {
      let start = minute();
      if (!minutes.length || start - minutes[minutes.length - 1] > BREAK_GAP) return 0;
      for (let i = minutes.length - 1; i >= 0 && minutes[i] > breakTaken && start - minutes[i] <= BREAK_GAP; i--) start = minutes[i];
      return minute() - start + 1;
    },
    takeBreak() {
      breakTaken = minute();
      localStorage.setItem(BREAK_KEY, String(breakTaken));
    },
    breaks: () => breaks,
    skips: () => skips,
    answer(took: boolean) {
      skips = took ? 0 : skips + 1;
      localStorage.setItem(BREAK_SKIPS_KEY, String(skips));
      if (!took) return;
      breaks = [...breaks.filter((b) => b > minute() - 1440), minute()];
      localStorage.setItem(BREAK_MINUTES_KEY, JSON.stringify(breaks));
      listeners.forEach((l) => l());
    },
  };
})();
