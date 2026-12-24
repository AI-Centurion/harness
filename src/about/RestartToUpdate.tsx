import { useState } from "react";
import { invoke } from "../transport";
import { type ReleaseNotes } from "./types";
import { detectMacGone } from "./detectMacGone";
import { useNotesPopover } from "./useNotesPopover";
import { captionUpgradeButton, fillProgress, nameUpgradeButton } from "./upgradeLabels";
import { UpgradeNotes } from "./UpgradeNotes";

// Downloading and restarting are left to the user, who may be typing in a terminal.
// The sidebar's upgrade button, labelled with the new version number; a failure shows on the version line.
// notes, when given, show while the button is hovered or focused from the keyboard; a phone has no hover, so there
// the info icon beside it toggles them. Escape, a tap outside or focus leaving closes them.
// progress: the share of the download done, from 0 to 1; null when it is not known.
export function RestartToUpdate({ version, state, notes, progress }: { version: string; state: string; notes: ReleaseNotes[]; progress: number | null }) {
  const [clicked, setClicked] = useState(false);
  const busy = clicked || state !== "available";
  const hasNotes = !busy && notes.length > 0;
  const { open, toggle, boxProps, openOnKeyboardFocus } = useNotesPopover(hasNotes);
  const upgrade = () => {
    setClicked(true);
    invoke("restart_to_update").catch(async () => {
      if (await detectMacGone("update button")) return;
      setClicked(false);
    });
  };
  return (
    <span {...boxProps}>
      <button
        className="update-restart"
        disabled={busy}
        style={fillProgress(progress)}
        aria-label={busy ? undefined : nameUpgradeButton(version)}
        aria-describedby={hasNotes ? "whats-new" : undefined}
        onFocus={openOnKeyboardFocus}
        onClick={upgrade}
      >
        {captionUpgradeButton(state, busy, version)}
      </button>
      {hasNotes && <UpgradeNotes version={version} notes={notes} open={open} toggle={toggle} />}
    </span>
  );
}
