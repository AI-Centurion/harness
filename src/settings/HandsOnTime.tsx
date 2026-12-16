import { useSyncExternalStore } from "react";
import { handsOn } from "./handsOn";

// Under the Claude usage rows on the Mac: how many minutes of each hour of today had input in this window.
// shortcut: the figure updates only when a new minute of input arrives, so it can stay high while the Mac sits idle.
export function HandsOnTime() {
  const minutes = useSyncExternalStore(handsOn.subscribe, handsOn.get);
  const breaks = handsOn.breaks();
  // One bar per local hour of today, 0 to 23; hours that have not happened yet stay empty.
  const midnight = new Date().setHours(0, 0, 0, 0) / 60_000;
  const hours = Array.from({ length: 24 }, (_, i) => {
    const start = midnight + i * 60;
    const inHour = (m: number) => m >= start && m < start + 60;
    return { start, count: minutes.filter(inHour).length, breaks: breaks.filter(inHour) };
  });
  const clock = (m: number) => new Date(m * 60_000).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", hourCycle: "h23" });
  return (
    <div className="muted account-usage" title="Minutes in each hour of today with any mouse or keyboard input in Harness">
      <div className="hands-on-bars" role="img" aria-label="Share of each hour of today with input in Harness">
        {hours.map(({ start, count, breaks }) => (
          <div
            key={start}
            title={`${new Date(start * 60_000).toLocaleTimeString([], { hour: "numeric" })}: ${Math.round((count / 60) * 100)}% (${count} min)${breaks.map((b) => `, break at ${clock(b)}`).join("")}`}
          >
            <span style={{ height: `${(count / 60) * 100}%` }} />
            {breaks.map((b) => (
              <i key={b} className="break-line" style={{ left: `${((b - start) / 60) * 100}%` }} />
            ))}
          </div>
        ))}
        <div className="hour-labels">
          {[0, 6, 12, 18, 24].map((h) => (
            <b key={h} style={{ left: `${(h / 24) * 100}%` }}>
              {h}
            </b>
          ))}
        </div>
      </div>
    </div>
  );
}
