import { type DiffFile } from "./types";
import { type FileSource } from "./files";
import { FileDocument } from "./FileDocument";
import { FileChanges } from "./FileChanges";

export function FileBody({ f, source, document }: { f: DiffFile; source: FileSource; document: boolean }) {
  return document ? <FileDocument f={f} source={source} /> : <FileChanges f={f} source={source} />;
}
