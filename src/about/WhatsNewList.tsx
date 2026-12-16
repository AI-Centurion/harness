import { type ReleaseNotes } from "./types";
import { openLink, REPO } from "./links";
import { WhatsNewItem } from "./WhatsNewItem";

// Plain text from the release pages (see whats_new in update.rs), never rendered as HTML or Markdown.
export function WhatsNewList({ notes }: { notes: ReleaseNotes[] }) {
  return (
    <div className="whats-new">
      {notes.map((n) => (
        <section key={n.version}>
          <h3>
            Version {n.version}
            <span className="whats-new-meta muted">
              {n.published && <> · {new Date(n.published).toLocaleDateString()}</>} ·{" "}
              <a href={`${REPO}/releases/tag/v${n.latest ?? n.version}`} onClick={openLink}>
                Release notes on GitHub
              </a>
            </span>
          </h3>
          <ul>
            {n.items.map((item, i) => <WhatsNewItem key={i} item={item} />)}
          </ul>
        </section>
      ))}
    </div>
  );
}
