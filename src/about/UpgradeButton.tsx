import { RestartToUpdate } from "./RestartToUpdate";
import { measureDownload, type UpdateStatus } from "./updateStatus";

// The upgrade button, once a newer version is found. A newer one replaces it, starting afresh.
export function UpgradeButton({ status }: { status: UpdateStatus }) {
  if (!("version" in status)) return null;
  return (
    <RestartToUpdate
      key={status.version}
      version={status.version}
      state={status.state}
      notes={status.state === "available" ? status.notes : []}
      progress={measureDownload(status)}
    />
  );
}
