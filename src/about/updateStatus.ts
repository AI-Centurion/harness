import { isRemote } from "../transport";
import { type UpdateReport } from "./types";

export type UpdateStatus = UpdateReport["status"];

// What the version line reads out about the update check.
export function describeUpdate(s: UpdateStatus) {
  switch (s.state) {
    case "up_to_date":
      return "Up to date";
    case "updating":
      return `Downloading ${s.version}…`;
    case "restarting":
      return `Restarting into ${s.version}…`;
    case "available":
      return `Version ${s.version} is available${isRemote ? " for your Mac" : ""}`;
    default:
      return "";
  }
}

// The share of the download done, from 0 to 1; null when not downloading or GitHub does not list the size.
export function measureDownload(s: UpdateStatus) {
  return s.state === "updating" && s.size ? Math.min(s.downloaded / s.size, 1) : null;
}
