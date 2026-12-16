import { useEffect, useState } from "react";
import { invoke } from "../transport";
import { Markdown } from "../markdown";
import { type FileSource } from "./files";

// A Markdown file rendered as it stands at the pull request's head commit, with its images and diagrams.
export function FileDocument({ source, path }: { source: FileSource; path: string }) {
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
  if (file.error !== undefined) return <p className="error diff-note">Could not load the document: {file.error}</p>;
  if (file.text === undefined) return <p className="muted diff-note">Loading…</p>;
  return (
    <div className="diff-document">
      <Markdown text={file.text} html cwd={source.cwd} file={{ reference: source.head, path }} />
    </div>
  );
}
