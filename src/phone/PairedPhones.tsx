import { invoke } from "../transport";
import { type PushPhone, type RemoteStatus, type RunRemote } from "./remote";

export function PairedPhones({ phones, run }: { phones: PushPhone[]; run: RunRemote }) {
  return (
    <>
      <div className="settings-row">
        <button className="close" onClick={() => run(invoke<RemoteStatus>("new_remote_token"))}>
          Make a new token
        </button>
        <span className="muted">
          Anyone who sees or photographs the code or token can pair a phone. A new token unpairs phones using the old
          one and stops their notifications.
        </span>
      </div>
      <h3>Phones getting notifications</h3>
      {phones.length ? (
        <ul className="list accounts-list">
          {phones.map((p) => (
            <li key={p.id} className="settings-row">
              <span>
                <span className="orb" role="img" aria-label="Connected" />
                {p.label}, added {new Date(p.added_at).toLocaleDateString()}
              </span>
              <button
                className="close"
                aria-label={`Remove ${p.label}`}
                onClick={() => run(invoke("remove_push_phone", { id: p.id }).then(() => invoke<RemoteStatus>("remote_access")))}
              >
                Remove
              </button>
            </li>
          ))}
        </ul>
      ) : (
        <p className="muted">None. On the phone, in Harness: Settings, then Turn on notifications.</p>
      )}
      {import.meta.env.DEV && (
        <p className="muted">
          This is a development build, so the phone gets the page in <code>dist/</code>, which{" "}
          <code>npm run dev</code> rebuilds whenever the UI changes. Reload the phone's page after a change.
        </p>
      )}
    </>
  );
}
