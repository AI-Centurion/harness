import type { ContextProgress, ContextToAdd } from "../dialogs";
import { stagedName } from "../dialogs/staged";
import { DependabotCheckbox } from "./DependabotCheckbox";
import { isReadOnly, useMe } from "../sharing";
import { FoldersColumn } from "./FoldersColumn";
import { GitHubColumn } from "./GitHubColumn";
import { GoogleDriveSection } from "./GoogleDriveSection";
import { useMessagingEnabled } from "../settings/useMessagingEnabled";
import { useAdding } from "./useAdding";

// The page of a project with no context yet: the person's GitHub repositories, the folders on the Mac and, where Google
// is available, their Google Drive, each added to the project with one click. Once one is in, a banner says so and offers the next step. Someone who cannot change
// the project reads only that it has no context yet.
export function NewProjectPage({ name, onAdd, onChat, onNewItem }: { name: string; onAdd: (items: ContextToAdd[], onProgress: ContextProgress) => Promise<void>; onChat: () => void; onNewItem: () => void }) {
  const readOnly = isReadOnly(useMe());
  const adding = useAdding(onAdd);
  const googleEnabled = useMessagingEnabled();
  if (readOnly)
    return (
      <div className="new-project">
        <p className="muted">This project has no context yet. Only its owner can add some.</p>
      </div>
    );
  return (
    <div className="new-project">
      <h1>Add context to {name}</h1>
      {adding.added.length > 0 && (
        <div className="added-banner" role="status">
          <span className="tick" aria-hidden="true">
            ✓
          </span>
          <span>
            <b>{adding.added.map(stagedName).join(", ")}</b> {adding.added.length === 1 ? "is" : "are"} in {name}.
          </span>
          <button type="button" data-primary onClick={onChat}>
            Start a chat
          </button>
          <button type="button" onClick={onNewItem}>
            New item…
          </button>
        </div>
      )}
      <DependabotCheckbox checked={adding.dependabot} onChange={adding.setDependabot} />
      <div className="source-columns">
        <GitHubColumn adding={adding} />
        <div>
          <FoldersColumn adding={adding} />
          {googleEnabled && <GoogleDriveSection adding={adding} />}
        </div>
      </div>
    </div>
  );
}
