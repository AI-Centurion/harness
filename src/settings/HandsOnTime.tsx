import { useSyncExternalStore } from "react";
import { plural, usePoll } from "../util";
import { handsOn } from "./handsOn";
import { press } from "../dayCharts";

// Under the Claude usage rows on the Mac: how many minutes of each hour of today had input in this window, and in a second chart
// beside it, how many queue items were finished in it across all projects, scaled to today's busiest hour.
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
    <div className="muted account-usage hands-on" title="Two charts side by side: on the left the minutes in each hour of today with any mouse or keyboard input in Harness, on the right the tickets closed in that hour, each with its own scale. Click for the metrics of every project." {...press(onOpen)}>
      <div className="hands-on-charts">
        <HourChart
          label="Share of each hour of today with input in Harness"
          columns={hours.map((h) => ({ ...h, height: h.count / 60, title: minutesTitle(h.start, h.count, h.breaks) }))}
          word="MINUTES"
          withBreaks
        />
        <HourChart
          label="Tickets closed in each hour of today"
          className="closed-bar"
          word="TICKETS"
          columns={hours.map((h) => ({ ...h, height: h.closed / Math.max(busiest, 1), title: closedTitle(h.start, h.closed) }))}
        />
      </div>
    </div>
  );
}

type Column = { start: number; breaks: number[]; height: number; title: string };

// One chart of 24 hour columns, each filled to `height` (0 to 1), with its own hour labels.
// `word` is written faintly behind the columns, stretched to the chart's full width and height.
function HourChart({ columns, label, className, word, withBreaks }: { columns: Column[]; label: string; className?: string; word: string; withBreaks?: boolean }) {
  return (
    <div className="hands-on-bars" role="img" aria-label={label}>
      {/* Bold capitals are about 0.72 of the font size tall, so 33 units on a 24-unit baseline fill the height. */}
      <svg className="chart-word" viewBox="0 0 100 24" preserveAspectRatio="none" aria-hidden="true">
        <text x="0" y="24" fontSize="33" fontWeight="bold" textLength="100" lengthAdjust="spacingAndGlyphs">
          {word}
        </text>
      </svg>
      {columns.map(({ start, breaks, height, title }) => (
        <div key={start} title={title}>
          <span className={className} style={{ height: `${height * 100}%` }} />
          {withBreaks &&
            breaks.map((b) => <i key={b} className="break-line" style={{ left: `${((b - start) / 60) * 100}%` }} />)}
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
  );
}

const clock = (m: number) => new Date(m * 60_000).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", hourCycle: "h23" });

const hourName = (start: number) => new Date(start * 60_000).toLocaleTimeString([], { hour: "numeric" });

// The tooltip of the hour starting at minute `start` on the minutes chart: its share of minutes with input and its breaks.
function minutesTitle(start: number, minutes: number, breaks: number[]) {
  const breakNotes = breaks.map((b) => `, break at ${clock(b)}`).join("");
  return `${hourName(start)}: ${Math.round((minutes / 60) * 100)}% (${minutes} min)${breakNotes}`;
}

// The tooltip of the hour starting at minute `start` on the tickets chart.
const closedTitle = (start: number, closed: number) => `${hourName(start)}: ${plural(closed, "ticket", "tickets")} closed`;
