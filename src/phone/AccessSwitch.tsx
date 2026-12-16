import { invoke } from "../transport";
import { type RemoteStatus, type RunRemote } from "./remote";

export function AccessSwitch({ run }: { run: RunRemote }) {
  return (
    <div className="settings-row">
      <label>
        Allow access from my phone over Tailscale
        <input
          type="checkbox"
          role="switch"
          className="switch"
          aria-describedby="phone-help"
          checked
          onChange={() => run(invoke<RemoteStatus>("set_remote_access", { on: false }))}
        />
      </label>
    </div>
  );
}
