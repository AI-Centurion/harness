import { type CSSProperties } from "react";
import { isRemote } from "../transport";

export function captionUpgradeButton(state: string, busy: boolean, version: string) {
  if (state === "restarting") return "Restarting…";
  return busy ? "Downloading…" : `↑ ${version}`;
}

export const nameUpgradeButton = (version: string) => `Update${isRemote ? " Harness on your Mac" : ""} to ${version} and restart`;

export const fillProgress = (progress: number | null) => (progress === null ? undefined : ({ "--progress": `${progress * 100}%` } as CSSProperties));
