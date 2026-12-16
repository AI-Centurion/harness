import { useEffect, useState } from "react";
import { invoke } from "../transport";
import { plural } from "../util";
import { type DiffFile } from "./types";
import { DiffBody } from "./DiffBody";
import { type FileSource } from "./files";
import { FileChanges } from "./FileChanges";

// A file of the pull request's view drawn only in part (src-tauri/src/git.rs `parse_diff`'s caps), with a button that
// loads its whole diff (`pull_request_file_diff`) in place of the part. A file with no lines drawn is only mounted once
// opened, so it loads on mount, with a spinner in place of the button.
export function CappedChanges({ f, source, number }: { f: DiffFile; source: FileSource; number: number }) {
  const [whole, setWhole] = useState<{ file: DiffFile | null } | { error: string } | "loading" | null>(null);
  const load = () => {
    setWhole("loading");
    invoke<{ file: DiffFile | null }>("pull_request_file_diff", { cwd: source.cwd, number, path: f.path }).then(setWhole, (e) => setWhole({ error: String(e) }));
  };
  const drawn = f.lines.length > 0;
  useEffect(() => {
    if (!drawn) load();
  }, []);
  if (whole && typeof whole === "object" && "file" in whole) {
    return whole.file ? <FileChanges f={whole.file} source={source} /> : <p className="muted diff-note">The pull request no longer changes this file.</p>;
  }
  const failed = whole && typeof whole === "object" ? whole.error : undefined;
  return (
    <>
      {drawn && <DiffBody f={f} />}
      <p className="diff-note diff-more">
        {!drawn && failed === undefined && <span className="spinner" role="status" aria-label="Loading diff" />}
        {drawn && (
          <button disabled={whole === "loading"} onClick={load}>
            {whole === "loading" ? "Loading…" : `Show ${plural(f.left, "more line", "more lines")}`}
          </button>
        )}
        {failed !== undefined && (
          <>
            <span className="error">Could not load the diff: {failed}</span>
            {!drawn && <button onClick={load}>Try again</button>}
          </>
        )}
      </p>
    </>
  );
}
