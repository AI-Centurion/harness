import { useSyncExternalStore } from "react";
import { plural, usePoll } from "../util";
import { handsOn } from "./handsOn";
import { press } from "../dayCharts";

// Under the Claude usage rows on the Mac: how many minutes of each hour of today had input in this window, and beside
// each hour's bar, how many queue items were finished in it across all projects, scaled to today's busiest hour.
// A click, Enter or Space on it calls `onOpen`, which opens the metrics of every project.
// shortcut: the figure updates only when a new minute of input arrives, so it can stay high while the Mac sits idle.
export function HandsOnTime({ onOpen }: { onOpen: () => void }) {
  const minutes = useSyncExternalStore(handsOn.subscribe, handsOn.get);
  const breaks = handsOn.breaks();
  const [answer] = usePoll<number[]>("tickets_closed_today", "", true, 60_000);
  const closedPerHour = Array.isArray(answer) ? answer : [];
  const busiest = Math.max(0, ...closedPerHour);
  // One bar per local hour of today, 0 to 23; hours that have not happened yet stay empty.
  const midnight = new Date().setHours(0, 0, 0, 0) / 60_000;
  const hours = Array.from({ length: 24 }, (_, i) => {
    const start = midnight + i * 60;
    const inHour = (m: number) => m >= start && m < start + 60;
    return { start, count: minutes.filter(inHour).length, breaks: breaks.filter(inHour), closed: closedPerHour[i] ?? 0 };
  });
  return (
    <div className="muted account-usage hands-on" title="Minutes in each hour of today with any mouse or keyboard input in Harness, and beside them the tickets closed in that hour. Click for the metrics of every project." {...press(onOpen)}>
      <div className="hands-on-bars" role="img" aria-label="Share of each hour of today with input in Harness, and tickets closed in each hour">
        {hours.map(({ start, count, breaks, closed }) => (
          <div key={start} title={hourTitle(start, count, breaks, closed)}>
            <span style={{ height: `${(count / 60) * 100}%` }} />
            <span className="closed-bar" style={{ height: `${busiest ? (closed / busiest) * 100 : 0}%` }} />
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

const clock = (m: number) => new Date(m * 60_000).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", hourCycle: "h23" });

// The tooltip of the hour starting at minute `start`: its share of minutes with input, its breaks and its closed tickets.
function hourTitle(start: number, minutes: number, breaks: number[], closed: number) {
  const hour = new Date(start * 60_000).toLocaleTimeString([], { hour: "numeric" });
  const breakNotes = breaks.map((b) => `, break at ${clock(b)}`).join("");
  return `${hour}: ${Math.round((minutes / 60) * 100)}% (${minutes} min)${breakNotes}, ${plural(closed, "ticket", "tickets")} closed`;
}
