import { useEffect, useState, type ReactElement } from "react";
import { invoke } from "../transport";
import { Markdown } from "../markdown";
import { type DiffFile, type DiffLine } from "./types";
import { type FileSource } from "./files";
import { textBeforeChanges } from "./documentChanges";
import { DocumentChangesView } from "./DocumentChangesView";
import { useWholeDiff, type WholeDiff } from "./useWholeDiff";

// A Markdown file's changes rendered as a document: its text at the pull request's head commit, compared with the text
// before, which the diff gives back. A diff past the view's caps is loaded whole first. A new file shows in full, as
// does one whose diff cannot be had or does not fit.
export function FileDocument({ f, source }: { f: DiffFile; source: FileSource }) {
  const head = useHeadText(source, f.path);
  const capped = f.left > 0;
  const whole = useWholeDiffWhenCapped(capped, source, f.path);
  if (head.error !== undefined) return <p className="error diff-note">Could not load the document: {head.error}</p>;
  if (head.text === undefined) return <p className="muted diff-note">Loading…</p>;
  const wholeDocument = (note?: string) => <WholeDocument text={head.text!} source={source} path={f.path} note={note} />;
  if (f.status === "added") return wholeDocument();
  if (capped && source.number === undefined) return wholeDocument("This diff is too long to compare here, so this is the whole document.");
  const lines = capped ? readWholeDiffLines(whole) : f.lines;
  if (!Array.isArray(lines)) return lines;
  const before = textBeforeChanges(head.text, lines);
  if (before === null) return wholeDocument("The diff does not match the file at the head commit, so this is the whole document.");
  return <DocumentChangesView before={before} after={head.text} source={source} path={f.path} />;
}

// The whole diff's lines, or what shows while it loads or once it could not be had.
function readWholeDiffLines(whole: WholeDiff): DiffLine[] | ReactElement {
  if (whole && typeof whole === "object" && "error" in whole) return <p className="error diff-note">Could not load the diff: {whole.error}</p>;
  if (!whole || whole === "loading") return <p className="muted diff-note">Loading…</p>;
  if (!whole.file) return <p className="muted diff-note">The pull request no longer changes this file.</p>;
  return whole.file.lines;
}

// A capped file's whole diff, loaded once there is a pull request number to load it by.
function useWholeDiffWhenCapped(capped: boolean, source: FileSource, path: string) {
  const [whole, load] = useWholeDiff(source.cwd, source.number, path);
  useEffect(() => {
    if (capped && source.number !== undefined) load();
  }, [capped, source.head]);
  return whole;
}

// The file's text at the head commit, or why it could not be loaded.
function useHeadText(source: FileSource, path: string) {
  const [file, setFile] = useState<{ text?: string; error?: string }>({});
  useEffect(() => {
    let live = true;
    setFile({});
    invoke<string>("pull_request_text", { cwd: source.cwd, reference: source.head, path }).then(
      (text) => live && setFile({ text }),
      (e) => live && setFile({ error: String(e) }),
    );
    return () => void (live = false);
  }, [source.cwd, source.head, path]);
  return file;
}

function WholeDocument({ text, source, path, note }: { text: string; source: FileSource; path: string; note?: string }) {
  return (
    <div className="diff-document">
      {note && <p className="muted document-note">{note}</p>}
      <Markdown text={text} html cwd={source.cwd} file={{ reference: source.head, path }} />
    </div>
  );
}
