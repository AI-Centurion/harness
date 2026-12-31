import { useState } from "react";
import { invoke } from "../transport";
import { type DiffFile } from "./types";

// A file's whole diff in pull request `number`, past the view's caps (`pull_request_file_diff`): null until `load`
// is called, then loading, then the file (null once the pull request no longer changes it) or why it could not load.
export type WholeDiff = { file: DiffFile | null } | { error: string } | "loading" | null;

export function useWholeDiff(cwd: string, number: number | undefined, path: string): [WholeDiff, () => void] {
  const [whole, setWhole] = useState<WholeDiff>(null);
  const load = () => {
    setWhole("loading");
    invoke<{ file: DiffFile | null }>("pull_request_file_diff", { cwd, number, path }).then(setWhole, (e) => setWhole({ error: String(e) }));
  };
  return [whole, load];
}
