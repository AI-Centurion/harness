import { type MergeControlsProps } from "./MergeControls";

export function ConflictActions({ pr, flow, request, buttons }: Omit<MergeControlsProps, "deklonk" | "production">) {
  const asked = buttons.resolveAsked === pr.headRefOid;
  const resolve = () => {
    buttons.setResolveAsked(pr.headRefOid);
    flow.setMergeError(null);
    request("Resolve conflicts.", "conflict")
      .then(buttons.setResolveSent)
      .catch((e) => {
        flow.setMergeError(String(e));
        buttons.setResolveAsked("");
      });
  };
  return (
    <>
      <button className="open" disabled={asked} onClick={resolve}>
        Resolve conflicts
      </button>
      {asked && (
        <span className="muted" role="status">
          {buttons.resolveSent}
        </span>
      )}
    </>
  );
}
