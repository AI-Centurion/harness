import { useEffect, useState } from "react";
import { HelpTip } from "../HelpTip";
import { HELP_LINKS } from "../helpLinks";
import { invoke } from "../transport";
import { MainTokenForm } from "./MainTokenForm";

// Settings → Accounts on the Mac: whether the main login has a token for tasks on GitHub, and creating or replacing it.
export function MainTokenSetting() {
  // Null until the Keychain has answered.
  const [saved, setSaved] = useState<boolean | null>(null);
  const [creating, setCreating] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => void invoke<boolean>("main_claude_token_saved").then(setSaved, (e) => setError(String(e))), []);

  return (
    <div className="main-token-setting">
      <div className="settings-row">
        <span>
          Main login's token for GitHub{saved !== null && <span className="muted">: {saved ? "saved" : "none"}</span>}
        </span>
        <button className="close" disabled={creating} onClick={() => setCreating(true)}>
          {saved ? "Replace token" : "Create token"}
        </button>
        <HelpTip about="Main login's token for GitHub" links={[HELP_LINKS.authentication]}>
          <p>
            Tasks that run on GitHub sign in to Claude with a token from <code>claude setup-token</code>. With one saved here, "Save Claude
            token to GitHub" (Settings → Remote connection) can use the main login. The token lasts one year and is stored in this Mac's
            Keychain.
          </p>
          <p>Sessions on this Mac do not use it: they keep the full login, so they can use Remote Control, the claude.ai connectors and artifacts.</p>
        </HelpTip>
      </div>
      {creating && (
        <MainTokenForm
          cancelLabel="Cancel"
          onCancel={() => setCreating(false)}
          onSaved={() => {
            setCreating(false);
            setSaved(true);
            setError(null);
          }}
        />
      )}
      {error && <p className="error">{error}</p>}
    </div>
  );
}
