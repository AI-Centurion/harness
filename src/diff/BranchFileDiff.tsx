import { useEffect, useState } from "react";
import { invoke } from "../transport";
import { baseName } from "../util";
import { useShowPane } from "../chat";
import { type DiffFile } from "./types";
import { DiffFiles } from "./DiffFiles";
import { StartChatButton } from "../StartChatButton";

// One file a branch changed, as src-tauri/src/git.rs `branch_file_diff` gives it: the name of the branch it is compared
// with, the commit where the branch left it, the commit at the branch's tip, and the file's diff, null if the branch no
// longer changes it.
type BranchFile = { base: string; baseCommit: string; head: string; file: DiffFile | null };

// The changes to `path` (renamed from `from`) on `branch` since it left its base branch, drawn open as a file of the
// pull request page, with Chat about it.
export function BranchFileDiff({ cwd, branch, path, from, onChat }: { cwd: string; branch: string; path: string; from?: string; onChat: (text: string) => Promise<boolean> }) {
  const [answer, setAnswer] = useState<BranchFile | string | null>(null);
  useShowPane({ kind: "branch-diff", key: `${cwd}\n${branch}\n${from ?? ""}\n${path}`, name: `${baseName(path)} on ${branch}`, pane: null });
  useEffect(() => {
    let live = true;
    setAnswer(null);
    invoke<BranchFile>("branch_file_diff", { cwd, branch, path, from: from ?? null }).then(
      (a) => live && setAnswer(a),
      (e) => live && setAnswer(String(e)),
    );
    return () => void (live = false);
  }, [cwd, branch, path, from]);
  if (answer === null) return <p className="muted">Loading…</p>;
  if (typeof answer === "string") return <p className="error">{answer}</p>;
  return (
    <div className="pane">
      <div className="diff" tabIndex={0} aria-label={`Changes to ${path} on ${branch}`}>
        <header className="diff-head">
          <h2>
            {branch} compared with {answer.base}
          </h2>
          <div className="actions">
            <StartChatButton text={`About the changes to ${path}${from ? ` (renamed from ${from})` : ""} on branch ${branch} in ${cwd}.`} onChat={onChat} />
          </div>
        </header>
        {answer.file ? (
          <DiffFiles files={[answer.file]} source={{ cwd, head: answer.head, base: answer.baseCommit }} open />
        ) : (
          <p className="muted diff-note">This branch no longer changes {path}.</p>
        )}
      </div>
    </div>
  );
}
