import { type RemoteStatus } from "./remote";
import { PairingCode } from "./PairingCode";

export function PairingDetails({ status, url }: { status: RemoteStatus; url: string | null | undefined }) {
  if (!url)
    return (
      <p className="error" role="status">
        {status.error ?? "Tailscale is not running on this Mac, so the phone cannot connect. Start it; this updates within seconds."}
      </p>
    );
  return (
    <div className="pair-main">
      <PairingCode link={`${url}#${status.token}`} />
      <div>
        <p>Scan with the phone's camera, or open this on the phone:</p>
        <p>
          <strong>{url}</strong>
        </p>
        <p>
          and enter the pairing token: <code>{status.token}</code>
        </p>
        {status.https_url ? (
          <p className="muted">Android: to keep it on the home screen, open the address in Chrome and choose Install app from the menu.</p>
        ) : (
          <p className="muted" role="status">
            Not HTTPS, so it cannot be installed as an app on the phone. {status.https_error}
          </p>
        )}
      </div>
    </div>
  );
}
