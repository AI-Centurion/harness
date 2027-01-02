import { baseName } from "../util";
import { ContextIcon, TrashIcon } from "../icons";
import { Group } from "./Group";
import { type FileTrees } from "./types";

// Whether a context is a copy of a Google Drive document (src-tauri/src/google/copies.rs).
const isDriveCopy = (path: string) => /\/projects\/[^/]+\/google-drive\/[^/]+$/.test(path);

export function ProjectContextGroup({
  project,
  contexts,
  folderRepos,
  trees,
  onAdd,
  onRemove,
}: {
  project: string;
  contexts: string[];
  folderRepos: Record<string, string>;
  trees: FileTrees;
  onAdd?: () => void;
  onRemove?: (path: string) => void;
}) {
  return (
    <Group
      project={project}
      text="Project context"
      icon={<ContextIcon />}
      fetches={0}
      busy={false}
      count={contexts.length}
      action={
        onAdd && (
          <button className="add" aria-label="Add project context" title="Add project context" onClick={onAdd}>
            +
          </button>
        )
      }
    >
      <ul>
        {contexts.flatMap((f) => {
          const name = folderRepos[f] ?? baseName(f);
          const label = `Remove ${name} from this project's context (${isDriveCopy(f) ? "the document stays in Google Drive" : "the folder stays on disk"})`;
          return [
            <li key={f} className="item tree" title={f}>
              {trees.expandLabel(f, name)}
              <button className="remove trash" aria-label={label} title={label} onClick={() => onRemove?.(f)}>
                <TrashIcon />
              </button>
            </li>,
            trees.fileTree(f),
          ];
        })}
      </ul>
    </Group>
  );
}
