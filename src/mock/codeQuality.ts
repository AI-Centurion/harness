// The Code quality menu in the mock: presses kept per pull request, and code_quality_status worked out from them as
// src-tauri/src/commands/quality.rs does, with no commits after any press.
import type { QualityStatus } from "../diff/CodeQualityMenu";

type Args = Record<string, unknown>;

// util/branchWork.ts `CODE_QUALITY`, copied: importing ../util here would load the transport before mock/main.ts
// puts the mocked back end in place.
const CODE_QUALITY = ["tests", "split", "mutation", "clean", "deklonk"];

// The steps pressed before on each pull request, by "<folder>#<number>": #41 in harness had its tests added.
export const PRESSES: Record<string, string[]> = { "/Users/me/workspace/harness#41": ["tests"] };

export function qualityStatus(pressed: string[]): QualityStatus {
  return { production: false, live: null, steps: CODE_QUALITY.map((step) => ({ step, ticked: pressed.includes(step), enabled: !pressed.includes(step) })) };
}

// code_quality_status, and add_finishing_item recording a press of a code-quality step.
export function qualityAnswers() {
  const presses = new Map(Object.entries(PRESSES).map(([k, v]) => [k, [...v]]));
  const key = (a: Args) => `${a.cwd}#${a.number}`;
  return {
    code_quality_status: (a: Args) => qualityStatus(presses.get(key(a)) ?? []),
    add_finishing_item: (a: Args) => {
      if (a.manual && CODE_QUALITY.includes(a.kind as string)) presses.set(key(a), [...(presses.get(key(a)) ?? []), a.kind as string]);
      return "added";
    },
  };
}
