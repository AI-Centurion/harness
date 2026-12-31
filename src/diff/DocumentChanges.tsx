import { useMemo, useState } from "react";
import { Markdown } from "../markdown";
import { plural } from "../util";
import { type FileSource } from "./files";
import { compareDocuments, parseDocument, shownBlocks } from "./documentChanges";
import { documentParts } from "./documentParts";

// The changed blocks of a Markdown file rendered in place, with the unchanged ones around them; the rest of the file
// folds behind buttons that open it.
export function DocumentChanges({ before, after, source, path }: { before: string; after: string; source: FileSource; path: string }) {
  const comparison = useMemo(() => {
    const [old, now] = [parseDocument(before), parseDocument(after)];
    const changes = compareDocuments(old.blocks, now.blocks);
    return { changes, shown: shownBlocks(changes), definitions: [...now.definitions, ...old.definitions] };
  }, [before, after]);
  const [opened, setOpened] = useState<Set<number>>(new Set());
  const parts = useMemo(() => documentParts(comparison.changes, comparison.shown, opened, comparison.definitions), [comparison, opened]);
  const changed = comparison.changes.some((c) => c.status !== "same");
  return (
    <div className="diff-document">
      {!changed && <p className="muted document-note">No change shows in the document.</p>}
      {parts.map((part) =>
        part.folded ? (
          <button key={part.start} className="document-fold" onClick={() => setOpened(new Set(opened).add(part.start))}>
            Show {plural(part.lines, "unchanged line", "unchanged lines")}
          </button>
        ) : (
          <Markdown key={part.start} text="" tree={part.tree} html cwd={source.cwd} file={{ reference: source.head, path }} />
        ),
      )}
    </div>
  );
}
