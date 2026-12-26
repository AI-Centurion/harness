import { useState } from "react";
import { qualityItemOn, type QueueItem, useDialogButton, usePoll, workOn } from "../util";
import { type PullRequestDiff, type Tokens } from "./types";
import { type MergeFlow } from "./useMergeFlow";
import { useKeptFiles } from "./useKeptFiles";
import { useApproval } from "./useApproval";
import { makeRequestSender } from "./requestSender";
import { type DiffViewProps } from "./DiffView";
import { usePrBarHeight } from "./usePrBarHeight";
import { describeRefreshError, OpenOnGitHubButton } from "./OpenOnGitHubButton";
import { RequestChangesDialog } from "./RequestChangesDialog";
import { PrChatDialog } from "./PrChatDialog";
import { useDescription } from "./useDescription";
import { useIdleButtons } from "./useIdleButtons";
import { PrHeading } from "./PrHeading";
import { PrErrors } from "./PrErrors";
import { MergeControls } from "./MergeControls";
import { ScreenshotHoldNote } from "./ScreenshotHold";
import { ReviewMenu } from "./ReviewMenu";
import { describePrStatus } from "./describePrStatus";
import { type FactContext } from "./facts";
import { PinnedFacts } from "./PinnedFacts";
import { usePrPins } from "./usePrPins";
import { InfoDropdown } from "./InfoDropdown";
import { DiffFiles } from "./DiffFiles";
import { repoLabel, useFolderRepos } from "../project/useFolderRepos";

const formatPrRef = (repo: string | undefined, number: number) => `${repo ? `${repo} ` : ""}#${number}`;

// The worker kept for this pull request while its checks run, if any.
const findChecksHolder = (workers: QueueItem[], branch: string) => workers.find((w) => w.state === "checks" && w.branch === branch && w.worker_pane);

// The loaded pull request: its heading, actions, pinned facts, description and files. A merged or closed pull request (a
// child opened from its parent's commits) shows read-only, with only Open on GitHub, Chat and Info.
export function PullRequestPage({ project, name, cwd, number, workers, multi, chat, onOpenPr, onSent, onWorker, pr, flow, refreshError, firstLoad }: DiffViewProps & { pr: PullRequestDiff; flow: MergeFlow; refreshError: string | null; firstLoad: boolean }) {
  const folderRepos = useFolderRepos(multi ? [cwd] : undefined);
  const ref = formatPrRef(multi ? repoLabel(folderRepos, cwd) : undefined, number);
  // Input, output, cache read and cache write tokens of the sessions that worked on the branch (src-tauri/src/usage.rs).
  const [tokens] = usePoll<Tokens>("pull_request_tokens", cwd, pr.headRefName !== "", 30000, undefined, pr.headRefName);
  const files = useKeptFiles(pr);
  const description = useDescription(pr.body, cwd);
  const requestDialog = useDialogButton();
  const [openError, setOpenError] = useState<string | null>(null);
  const approval = useApproval(cwd, number);
  const buttons = useIdleButtons();
  const closed = pr.state !== "OPEN";
  const quality = qualityItemOn(workers, pr.headRefName);
  const holder = findChecksHolder(workers, pr.headRefName);
  const request = makeRequestSender(cwd, number, pr, ref, holder);
  const chatDialog = useDialogButton();
  const pins = usePrPins();
  const facts: FactContext = { pr, files, tokens, closed, busy: workOn(workers, pr.headRefName), onOpenPr, onWorker };
  const unpinned = pins.unpinned(closed);
  const bar = usePrBarHeight();
  return (
    <div className="pane">
      <div className="diff" tabIndex={0} aria-label={`Changes in pull request ${ref}`}>
        <header className="diff-head pr-head">
          <div ref={bar} className="pr-bar">
            <PrHeading pr={pr} reference={ref} loading={firstLoad} />
            <div className="actions">
              <MergeControls pr={pr} flow={flow} quality={quality} request={request} buttons={buttons} />
              {!closed && <ReviewMenu pr={pr} approval={approval} requestButton={requestDialog.button} onRequestChanges={requestDialog.show} />}
              <button ref={chatDialog.button} className="open" onClick={() => (chat.onOpen(), chatDialog.show())}>
                Chat
              </button>
              <OpenOnGitHubButton cwd={cwd} number={number} onError={setOpenError} />
              <InfoDropdown facts={facts} unpinned={unpinned} onPin={(id, pinned) => pins.set(closed, id, pinned)} />
            </div>
          </div>
          <PrErrors errors={[flow.mergeError, approval.approveError, openError, pins.error, describeRefreshError(refreshError)]} />
          {!closed && pr.lacksScreenshots && <ScreenshotHoldNote />}
          <PinnedFacts facts={facts} unpinned={unpinned} status={describePrStatus(pr, quality)} />
        </header>
        {description && <div className="pr-description">{description}</div>}
        <DiffFiles files={files} source={{ cwd, head: pr.headRefOid, base: pr.baseRefName, number }} />
      </div>
      {requestDialog.open && (
        <RequestChangesDialog project={project} cwd={cwd} number={number} reference={ref} holder={holder} request={request} onSent={onSent} onClose={requestDialog.close} />
      )}
      {chatDialog.open && <PrChatDialog project={project} name={name} cwd={cwd} number={number} reference={ref} pr={pr} chat={chat} onClose={chatDialog.close} />}
    </div>
  );
}
