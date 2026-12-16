import { type QueueItem } from "../util";
import { type SendRequest } from "./types";
import { RequestDialog } from "./RequestDialog";

export type PrDialogProps = { project: string; cwd: string; number: number; reference: string; onClose: () => void };

// `holder`: the worker kept for this pull request, which gets the request in place of the queue.
export function RequestChangesDialog({ project, cwd, number, reference, holder, request, onSent, onClose }: PrDialogProps & { holder: QueueItem | undefined; request: SendRequest; onSent: () => void }) {
  return (
    <RequestDialog
      project={project}
      draft={`request:${cwd}#${number}`}
      label={`What should change in pull request ${reference}?`}
      note={holder ? "Sent to the agent working on this pull request." : "Added to the front of the project's queue."}
      onSend={request}
      onSent={onSent}
      onClose={onClose}
    />
  );
}
