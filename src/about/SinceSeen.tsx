import { type ReleaseNotes } from "./types";
import { KindList } from "./KindList";
import { releaseLink } from "./ReleaseColumns";

// Above the per-version list: the items of every version since the one running when the dialog was last opened, together.
export function SinceSeen({ running, notes }: { running: string; notes: ReleaseNotes[] }) {
  const skipped = notes.map((n) => n.version).filter((v) => v !== running);
  return (
    <section className="whats-new" aria-labelledby="since-seen">
      <h3 id="since-seen">New since you last looked</h3>
      <div className="release-row">
        <div className="release-versions">
          <span>{releaseLink(running)}</span>
          {skipped.length > 0 && (
            <span className="muted">
              skipped{" "}
              {skipped.map((v, i) => (
                <span key={v}>
                  {i > 0 && ", "}
                  {releaseLink(v)}
                </span>
              ))}
            </span>
          )}
        </div>
        <KindList items={notes.flatMap((n) => n.items)} />
      </div>
    </section>
  );
}
