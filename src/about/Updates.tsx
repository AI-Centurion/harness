import { useState } from "react";
import { type UpdateReport } from "./types";
import { usePoll } from "./usePoll";
import { AboutDialog } from "./AboutDialog";
import { StatusOrb } from "./StatusOrb";
import { UpdateStatusLine } from "./UpdateStatusLine";
import { UpgradeButton } from "./UpgradeButton";
import { PlusIcon } from "../icons";

// The sidebar's version line, which follows the update check (see update.rs), with an upgrade button once a newer
// version is found; checks go on after that, and a newer one replaces it. Nothing is downloaded before a click. The
// plus button after the version starts an issue-report conversation (`reportIssue`), when given.
export function Updates({ reportIssue }: { reportIssue?: () => void }) {
  const [report, setReport] = useState<UpdateReport | null>(null);
  const [about, setAbout] = useState(false);
  // Often enough to follow a check and an update as they happen; update_status only reads a lock.
  // Faster while downloading, so the upgrade button's fill moves smoothly.
  usePoll<UpdateReport>("update_status", report?.status.state === "updating" ? 500 : 2000, setReport, () => {});
  if (!report?.status) return null;
  const s = report.status;
  const busy = s.state === "updating" || s.state === "restarting";
  return (
    <div className="muted version" aria-busy={busy}>
      <StatusOrb />
      <button className={`about-open${busy ? " busy" : ""}`} aria-label={`About Harness ${report.version}`} onClick={() => setAbout(true)}>
        Harness {report.version}
      </button>
      {reportIssue && (
        <button className="report-issue" aria-label="Feature or bug" title="Feature or bug" onClick={reportIssue}>
          <PlusIcon />
        </button>
      )}
      {about && <AboutDialog version={report.version} updating={busy} onClose={() => setAbout(false)} />}
      <UpgradeButton status={s} />
      <UpdateStatusLine status={s} />
    </div>
  );
}
