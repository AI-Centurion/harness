import { type DiffFile } from "./types";
import { DiffBody } from "./DiffBody";
import { type FileSource, isImage } from "./files";
import { CappedChanges } from "./CappedChanges";
import { ImageChanges } from "./ImageChanges";

export function FileChanges({ f, source }: { f: DiffFile; source: FileSource }) {
  if (f.binary && isImage(f.path)) return <ImageChanges f={f} source={source} />;
  if (f.binary) return <p className="muted diff-note">Binary file, not shown.</p>;
  if (f.lines.length === 0 && f.left === 0) return <p className="muted diff-note">No changes to the text.</p>;
  // Keyed on the head commit, so a push drops lines loaded from the commit before.
  if (f.left > 0 && source.number !== undefined) return <CappedChanges key={source.head} f={f} source={source} number={source.number} />;
  return (
    <>
      {f.lines.length > 0 && <DiffBody f={f} />}
      {f.left > 0 && <p className="muted diff-note">{f.left} more lines not shown.</p>}
    </>
  );
}
