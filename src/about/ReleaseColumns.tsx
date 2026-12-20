import { type ReleaseNotes } from "./types";
import { openLink, REPO } from "./links";
import { isBreaking } from "./releaseKinds";
import { KindList } from "./KindList";

export const releaseLink = (v: string, label = v) => (
  <a href={`${REPO}/releases/tag/v${v}`} onClick={openLink}>
    {label}
  </a>
);

// The About dialog's notes: one section per minor version, shown as X.Y.*, linked to its newest release, then the items of all its patches in one list.
export function ReleaseColumns({ notes }: { notes: ReleaseNotes[] }) {
  return (
    <div className="whats-new">
      {notes.map((n) => {
        const label = `${n.version.split(".").slice(0, 2).join(".")}.*`;
        const newest = n.latest!; // ReleaseColumns only gets groups made by byMinor
        return (
          <section key={n.version} className="release-row" aria-label={`Version ${label}`}>
            <div className="release-versions">
              <span>{releaseLink(newest, label)}</span>
              {n.items.some((i) => isBreaking(i.text)) && (
                <a href={`${REPO}/releases/tag/v${newest}`} onClick={openLink}>
                  Breaking changes
                </a>
              )}
            </div>
            <KindList items={n.items} />
          </section>
        );
      })}
    </div>
  );
}
