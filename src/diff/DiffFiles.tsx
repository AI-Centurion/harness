import { type DiffFile } from "./types";
import { type FileSource } from "./files";
import { usePathSet } from "./usePathSet";
import { DiffFileSection } from "./DiffFileSection";

// `documents`: the Markdown files switched to show as documents; switching one opens it. `open`: the files start open.
export function DiffFiles({ files, source, open = false }: { files: DiffFile[]; source: FileSource; open?: boolean }) {
  const opened = usePathSet("open-files", open ? files.map((f) => f.path) : []);
  const documents = usePathSet("files-as-documents");
  return (
    <>
      {files.length === 0 && <p className="muted diff-note">This pull request changes no files.</p>}
      {files.map((f) => (
        <DiffFileSection
          key={f.path}
          f={f}
          source={source}
          open={opened.has(f.path)}
          document={documents.has(f.path)}
          onToggle={() => opened.toggle(f.path)}
          onDocument={() => (documents.toggle(f.path), opened.add(f.path))}
        />
      ))}
    </>
  );
}
