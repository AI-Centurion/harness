import { type View } from "../util";
import { FileIcon, TrashIcon } from "../icons";
import { Group } from "./Group";
import { type FileBlock } from "./types";
import { FileButton } from "./FileButton";

type FilesGroupProps = {
  project: string;
  fetches: number;
  busy: boolean;
  count: number | undefined;
  blocks: FileBlock[];
  cwds: string[];
  rowKey: string;
  view: View | null;
  onView: (v: View) => void;
  onAddFile?: () => void;
  onRemoveFile?: (path: string) => void;
};

export function ImportantFilesGroup({ project, fetches, busy, count, blocks, cwds, rowKey, view, onView, onAddFile, onRemoveFile }: FilesGroupProps) {
  const currentFile = view?.session === rowKey ? view.file : undefined;
  return (
    <Group
      project={project}
      text="Important files"
      icon={<FileIcon />}
      fetches={fetches}
      busy={busy}
      count={count}
      action={
        onAddFile && (
          <button className="add" aria-label="Add an important file" title="Add an important file" onClick={onAddFile}>
            +
          </button>
        )
      }
    >
      <ul>
        {blocks.flatMap((b) => [
          b.heading && (
            <li key={`h${b.heading}`} className="file-context">
              {b.heading}
            </li>
          ),
          ...b.found.map((f) => (
            <li key={f.path} title={f.path}>
              <FileButton label={f.label} nested={!!b.heading} current={currentFile === f.path} onOpen={() => onView({ session: rowKey, file: f.path, label: f.label, cwd: f.cwd })} />
            </li>
          )),
          ...b.added.map((f) => (
            <li key={f.path} className="artifact-row" title={f.path}>
              <FileButton label={f.label} nested={!!b.heading} current={currentFile === f.path} onOpen={() => onView({ session: rowKey, file: f.path, label: f.label, cwd: f.cwd ?? cwds[0] })} />
              <button
                className="remove trash"
                aria-label={`Remove ${f.label} from important files (the file stays on disk)`}
                title={`Remove ${f.label} from important files (the file stays on disk)`}
                onClick={() => onRemoveFile?.(f.path)}
              >
                <TrashIcon />
              </button>
            </li>
          )),
        ])}
      </ul>
    </Group>
  );
}
