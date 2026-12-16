export function Time({ iso }: { iso: string }) {
  const d = new Date(iso);
  return (
    <time className="log-time" dateTime={iso} title={d.toLocaleString()}>
      {d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: "2-digit", hourCycle: "h23" })}
    </time>
  );
}
