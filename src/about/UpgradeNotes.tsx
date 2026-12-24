import { isRemote } from "../transport";
import { type ReleaseNotes } from "./types";
import { SettingsIcon } from "../settings/window/SettingsIcon";
import { WhatsNewList } from "./WhatsNewList";

// The upgrade button's notes, hidden until opened, and on a phone, which has no hover, an info icon that toggles them.
export function UpgradeNotes({ version, notes, open, toggle }: { version: string; notes: ReleaseNotes[]; open: boolean; toggle: () => void }) {
  return (
    <>
      {isRemote && (
        <button className="update-notes" aria-label={`What's new in ${version}`} aria-expanded={open} aria-controls="whats-new" onClick={toggle}>
          <SettingsIcon name="info" />
        </button>
      )}
      {/* Always in the page, hidden while closed, so screen readers read it as the button's description.
          Focusable so a click or a scroll inside does not count as focus leaving. */}
      <div id="whats-new" className="whats-new-popover" role="region" aria-label={`What's new in ${version}`} tabIndex={-1} hidden={!open}>
        <WhatsNewList notes={notes} />
      </div>
    </>
  );
}
