import { useRef, useState } from "react";
import { invoke } from "../transport";
import { openLink, QUEUE_LINK, usePoll } from "../util";
import { type PullRequestDiff } from "./types";
import { type MergeFlow } from "./useMergeFlow";
import { type MergeControlsProps } from "./MergeControls";
import { useDismiss } from "./useDismiss";
import { useFollowedState } from "../follow/screenStates";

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
  const [open, setOpen] = useFollowedState("code-quality", false);
  const [reload, setReload] = useState(0);
  const box = useRef<HTMLSpanElement>(null);
  useDismiss(open, () => setOpen(false), box);
  const [status] = usePoll<QualityStatus>("code_quality_status", flow.cwd, true, 30000, flow.number, undefined, reload);
  const loaded = typeof status === "object" ? status : null;
  const live = quality ?? loaded?.live ?? null;
  const press = (step: string) => {
    setOpen(false);
    startStep(flow, pr, step, buttons.setQualitySent).finally(() => setReload((n) => n + 1));
  };
  return (
    <>
      {live && (
        <button className="open" onClick={() => openLink(`${QUEUE_LINK}${live}`)}>
          Open #{live}
        </button>
      )}
      {typeof status === "string" && <span className="muted">Code quality: {status}</span>}
      {loaded && !loaded.production && (
        <span ref={box} className="pr-info">
          <button className="open" aria-expanded={open} aria-haspopup="menu" onClick={() => setOpen((o) => !o)}>
            Code quality ▾
          </button>
          {open && (
            <ul className="pr-info-list quality-list" role="menu" aria-label="Code quality">
              {loaded.steps.map((s) => (
                <li key={s.step} role="none">
                  <button role="menuitem" disabled={!s.enabled} onClick={() => press(s.step)}>
                    {LABELS[s.step] ?? s.step}
                    {s.ticked && (
                      <span className="quality-tick" aria-label="pressed before">
                        ✓
                      </span>
                    )}
                  </button>
                </li>
              ))}
            </ul>
          )}
        </span>
      )}
      {buttons.qualitySent && (
        <span className="muted" role="status">
          {buttons.qualitySent}
        </span>
      )}
    </>
  );
}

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
