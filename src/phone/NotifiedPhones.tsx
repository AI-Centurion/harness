import { invoke } from "../transport";
import { type PushPhone, type RemoteStatus, type RunRemote } from "./remote";

// The phones getting notifications from this Mac, each with Remove.
export function NotifiedPhones({ phones, run }: { phones: PushPhone[]; run: RunRemote }) {
  return (
    <>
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
        <p className="muted">None. On the phone, in Harness: Settings, General, then switch on Notifications.</p>
      )}
    </>
  );
}
