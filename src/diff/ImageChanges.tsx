import { type DiffFile } from "./types";
import { type FileSource } from "./files";
import { ImageVersion } from "./ImageVersion";

// An image file as it was on the base branch and as it is at the head commit; an added file has no before, a deleted
// one no after, and only a changed one has captions.
export function ImageChanges({ f, source }: { f: DiffFile; source: FileSource }) {
  const both = f.status !== "added" && f.status !== "deleted";
  return (
    <div className="diff-images">
      {f.status !== "added" && <ImageVersion caption={both ? "Before" : ""} cwd={source.cwd} reference={source.base} path={f.from} />}
      {f.status !== "deleted" && <ImageVersion caption={both ? "After" : ""} cwd={source.cwd} reference={source.head} path={f.path} />}
    </div>
  );
}
