import { type ReactNode, useState } from "react";
import { agentStep, useRefocus, type Worker } from "../util";
import { AgentIcon, ConversationIcon } from "../icons";
import { AgentDot, Dot } from "../queue";
import { AgentLine } from "./AgentLine";
import { EndWorkerButton } from "./EndWorkerButton";
import { NameField } from "./NameField";
import { RoleIcon } from "./RoleIcon";

const describeWorkerWait = (w: Worker) =>
  w.state === "talking" || w.agent_asking ? "Waiting for your reply" : w.state === "checks" ? "Waiting for checks" : "Waiting";

// An agent row's view-transition-name, the same in its group and under its pull request.
const agentMoveName = (w: Worker) => `agent-${w.id}`;

export type RenameWorker = (w: Worker, name: string) => Promise<string | null>;

type WorkerRowProps = {
  w: Worker;
  unread: boolean;
  selected: boolean;
  onWorker?: (id: number) => void;
  onEndWorker?: (w: Worker) => void;
  onRenameWorker?: RenameWorker;
  // The branch a conversation works on; it names the row in place of the label.
  branch?: string;
  // Buttons between the row's line and its trash button.
  children?: ReactNode;
};

// A queue worker, from Harness's own record of each item's pane and transcript. Double-clicking a conversation's row
// renames it in place, as double-clicking a project's name does.
export function WorkerRow({ w, unread, selected, onWorker, onEndWorker, onRenameWorker, branch, children }: WorkerRowProps) {
  const [renaming, setRenaming] = useState(false);
  const renameFocus = useRefocus();

  function stopRenaming() {
    renameFocus.arm();
    setRenaming(false);
  }

  if (renaming)
    return (
      <li data-anchor={`agent:${w.id}`} className="agent-row" style={{ viewTransitionName: agentMoveName(w) }}>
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
    <li data-anchor={`agent:${w.id}`} className="agent-row">
      <AgentLine
        name={w.state === "talking" ? (branch ?? w.label) : w.label}
        title={w.label}
        intent={agentStep(w) ?? undefined}
        working={w.agent_working}
        kind={w.role ? <RoleIcon role={w.role} /> : w.state === "talking" ? <ConversationIcon name={w.agent_name} /> : <AgentIcon label="Worker" number={w.agent_number ?? undefined} name={w.agent_name} onGitHub={w.agent_on_github} />}
        waiting={!w.agent_working}
        waitingLabel={describeWorkerWait(w)}
        dot={<><AgentDot asking={w.agent_asking} blocked={w.agent_blocked} />{unread && <Dot kind="unread" />}</>}
        selected={selected}
        onSelect={() => onWorker?.(w.id)}
        onDoubleClick={w.state === "talking" && onRenameWorker ? () => setRenaming(true) : undefined}
        lineRef={renameFocus.ref}
      />
      {children}
      {w.worker_pane && <EndWorkerButton w={w} onEnd={onEndWorker} />}
    </li>
  );
}
