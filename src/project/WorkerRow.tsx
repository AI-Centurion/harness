import { useState } from "react";
import { useRefocus, type Worker } from "../util";
import { AgentIcon, ConversationIcon } from "../icons";
import { AgentDot, Dot } from "../queue";
import { AgentLine } from "./AgentLine";
import { PreviewButtons } from "./PreviewButtons";
import { EndWorkerButton } from "./EndWorkerButton";
import { NameField } from "./NameField";

const describeWorkerWait = (w: Worker) =>
  w.state === "talking" || w.agent_asking ? "Waiting for your reply" : w.state === "checks" ? "Waiting for checks" : "Waiting";

export type RenameWorker = (w: Worker, name: string) => Promise<string | null>;

type WorkerRowProps = {
  w: Worker;
  unread: boolean;
  selected: boolean;
  onWorker?: (id: number) => void;
  onEndWorker?: (w: Worker) => void;
  onRenameWorker?: RenameWorker;
};

// A queue worker, from Harness's own record of each item's pane and transcript. Double-clicking a conversation's row
// renames it in place, as double-clicking a project's name does.
export function WorkerRow({ w, unread, selected, onWorker, onEndWorker, onRenameWorker }: WorkerRowProps) {
  const [renaming, setRenaming] = useState(false);
  const renameFocus = useRefocus();

  function stopRenaming() {
    renameFocus.arm();
    setRenaming(false);
  }

  if (renaming)
    return (
      <li className="agent-row">
        <NameField
          id={`rename-worker-${w.id}`}
          label="Conversation name"
          initial={w.label}
          onSubmit={async (name) => {
            // Double-clicking opens the field only with onRenameWorker.
            const err = await onRenameWorker!(w, name);
            if (!err) stopRenaming();
            return err;
          }}
          onCancel={stopRenaming}
        />
      </li>
    );
  return (
    <li className="agent-row">
      <AgentLine
        name={w.label}
        intent={w.step ?? undefined}
        working={w.agent_working}
        kind={w.state === "talking" ? <ConversationIcon /> : <AgentIcon label="Worker" number={w.agent_number ?? undefined} name={w.agent_name} />}
        waiting={!w.agent_working}
        waitingLabel={describeWorkerWait(w)}
        dot={<><AgentDot asking={w.agent_asking} blocked={w.agent_blocked} />{unread && <Dot kind="unread" />}</>}
        selected={selected}
        onSelect={() => onWorker?.(w.id)}
        onDoubleClick={w.state === "talking" && onRenameWorker ? () => setRenaming(true) : undefined}
        lineRef={renameFocus.ref}
      />
      <PreviewButtons urls={w.agent_previews} />
      {w.worker_pane && <EndWorkerButton w={w} onEnd={onEndWorker} />}
    </li>
  );
}
