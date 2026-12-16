import { invoke } from "../transport";
import { type RemoteStatus, type RunRemote } from "./remote";
import { PairingDetails } from "./PairingDetails";

// Nothing until the Mac answers; then a button to turn phone access on, or how to pair.
export function PairingMain({ status, url, run }: { status: RemoteStatus | null; url: string | null | undefined; run: RunRemote }) {
  if (!status) return null;
  if (!status.on)
    return (
      <div className="pair-main">
        <button className="primary" data-primary onClick={() => run(invoke<RemoteStatus>("set_remote_access", { on: true }))}>
          Turn on phone access
        </button>
      </div>
    );
  return <PairingDetails status={status} url={url} />;
}
