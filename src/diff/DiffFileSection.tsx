import { type DiffFile } from "./types";
import { Counts } from "./Counts";
import { type FileSource, isMarkdown } from "./files";
import { FileBody } from "./FileBody";
import { ViewSwitch } from "./ViewSwitch";

type DiffFileSectionProps = { f: DiffFile; source: FileSource; open: boolean; document: boolean; onToggle: () => void; onDocument: () => void };

export function DiffFileSection({ f, source, open, document, onToggle, onDocument }: DiffFileSectionProps) {
  const switchable = canShowAsDocument(f);
  return (
    <section className="diff-file" data-anchor={f.path}>
      <h3>
        <button aria-expanded={open} onClick={onToggle}>
          <span aria-hidden="true">{open ? "▾" : "▸"}</span>
          <span className="label">{formatFileLabel(f)}</span>
          {f.status && <span className="status">{f.status}</span>}
          <Counts f={f} />
        </button>
        {switchable && <ViewSwitch document={document} onChange={onDocument} />}
      </h3>
      {open && <FileBody f={f} source={source} document={switchable && document} />}
    </section>
  );
}

// A deleted Markdown file has no document at the head commit, so it has no switch.
const canShowAsDocument = (f: DiffFile) => isMarkdown(f.path) && f.status !== "deleted" && !f.binary;

const formatFileLabel = (f: DiffFile) => (f.status === "renamed" ? `${f.from} → ${f.path}` : f.path);
