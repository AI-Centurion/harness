import { useReducer } from "react";
import { invoke } from "../transport";
import { openLink, QUEUE_LINK, usePoll } from "../util";
import { type PullRequestDiff } from "./types";
import { type MergeFlow } from "./useMergeFlow";
import { type MergeControlsProps } from "./MergeControls";
import { ActionMenu } from "./ActionMenu";

// The menu's buttons, by the kind of item each adds (util/branchWork.ts `CODE_QUALITY`).
const LABELS: Record<string, string> = {
  tests: "Add unit test coverage",
  split: "Split large files",
  mutation: "Run mutation testing",
  clean: "Run clean code",
  deklonk: "Run all",
};

// src-tauri/src/commands/quality.rs `Status`.
type Step = { step: string; ticked: boolean; enabled: boolean };
export type QualityStatus = { production: boolean; live: number | null; steps: Step[] };

// "Code quality": a menu of steps, each adding an item that works on this pull request and opens one into its branch.
// A ✓ marks a step pressed before; it stays off until the pull request gets a commit of its own after the press, and
// every step is off while a code-quality item is live. Hidden for a pull request whose ticket was added in Production,
// which gets its code-quality item by itself. "Open #n" opens the live item.
export function CodeQualityMenu({ pr, flow, quality, buttons }: Omit<MergeControlsProps, "request">) {
  // A new object on each press, so usePoll reads the status again.
  const [reload, reloadStatus] = useReducer(() => ({}), {});
  const [status] = usePoll<QualityStatus>("code_quality_status", flow.cwd, true, 30000, flow.number, undefined, reload);
  const loaded = typeof status === "object" ? status : null;
  const press = (step: string) => {
    startStep(flow, pr, step, buttons.setQualitySent).finally(reloadStatus);
  };
  return (
    <>
      <OpenLiveItem live={findLiveItem(quality, loaded)} />
      {typeof status === "string" && <span className="muted">Code quality: {status}</span>}
      {loaded && !loaded.production && <QualityStepMenu steps={loaded.steps} press={press} />}
      <SentNote text={buttons.qualitySent} />
    </>
  );
}

// The live code-quality item: the one the page knows of, else the one the status names.
const findLiveItem = (quality: number | null, loaded: QualityStatus | null) => quality ?? loaded?.live ?? null;

const OpenLiveItem = ({ live }: { live: number | null }) =>
  live && (
    <button className="open" onClick={() => openLink(`${QUEUE_LINK}${live}`)}>
      Open #{live}
    </button>
  );

const QualityStepMenu = ({ steps, press }: { steps: Step[]; press: (step: string) => void }) => (
  <ActionMenu label="Code quality" stateKey="code-quality">
    {(close) => steps.map((s) => <QualityStep key={s.step} step={s} onPress={() => (close(), press(s.step))} />)}
  </ActionMenu>
);

const QualityStep = ({ step, onPress }: { step: Step; onPress: () => void }) => (
  <li role="none">
    <button role="menuitem" disabled={!step.enabled} onClick={onPress}>
      {LABELS[step.step] || step.step}
      {step.ticked && (
        <span className="quality-tick" aria-label="pressed before">
          ✓
        </span>
      )}
    </button>
  </li>
);

// What the last press did, read out.
const SentNote = ({ text }: { text: string }) =>
  text && (
    <span className="muted" role="status">
      {text}
    </span>
  );

const describeStep = (r: string, label: string) =>
  r === "skipped"
    ? "A code quality item is already working on this pull request."
    : r === "joined"
      ? `Sent to the agent working on its branch: ${label}.`
      : `Started: ${label}.`;

function startStep(flow: MergeFlow, pr: PullRequestDiff, step: string, setSent: (text: string) => void) {
  flow.setMergeError(null);
  return invoke<string>("add_finishing_item", { cwd: flow.cwd, kind: step, number: flow.number, title: pr.title, branch: pr.headRefName, note: "", manual: true })
    .then((r) => setSent(describeStep(r, LABELS[step] ?? step)))
    .catch((e) => flow.setMergeError(String(e)));
}
