import { useState } from "react";
import { HelpTip } from "../../HelpTip";
import { HELP_LINKS } from "../../helpLinks";
import { MainTokenForm } from "../MainTokenForm";
import { SettingsCardBody } from "../window/SettingsCard";
import { SettingsRow } from "../window/SettingsRow";

// Whether the main login has a token for GitHub runners, and creating or replacing it. `saved` is null until the
// Keychain has answered.
export function MainTokenRow({ saved, setSaved }: { saved: boolean | null; setSaved: (saved: boolean) => void }) {
  const [creating, setCreating] = useState(false);
  return (
    <>
      <SettingsRow
        icon="key"
        name="Main login's token"
        help={
          <HelpTip about="Main login's token" links={[HELP_LINKS.authentication]}>
            <p>
              GitHub runners sign in to Claude with a token from <code>claude setup-token</code>. It lasts one year and is stored in this Mac's
              Keychain.
            </p>
            <p>Sessions on this Mac do not use it: they keep the full login, with Remote Control, the claude.ai connectors and artifacts.</p>
          </HelpTip>
        }
      >
        {saved !== null && <span className="muted">{saved ? "Saved" : "None"}</span>}
        <button className="close" aria-label={`${saved ? "Replace" : "Create"} the main login's token`} disabled={creating} onClick={() => setCreating(true)}>
          {saved ? "Replace" : "Create"}
        </button>
      </SettingsRow>
      {creating && (
        <SettingsCardBody>
          <MainTokenForm
            cancelLabel="Cancel"
            onCancel={() => setCreating(false)}
            onSaved={() => {
              setCreating(false);
              setSaved(true);
            }}
          />
        </SettingsCardBody>
      )}
    </>
  );
}
