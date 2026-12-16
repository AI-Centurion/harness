import { useState } from "react";
import { invoke, isRemote } from "../transport";
import { type FolderOptions } from "./folderOptions";
import { FolderLocation } from "./FolderLocation";
import { FolderPicker } from "./FolderPicker";

export function FolderTab({
  options,
  optionsError,
  exclude,
  adding,
  phone,
  onStage,
}: {
  options: FolderOptions | null;
  optionsError: string | null;
  exclude: string[];
  adding: boolean;
  phone: boolean;
  onStage: (path: string) => void;
}) {
  const [pickError, setPickError] = useState<string | null>(null);

  // The Mac's own folder picker, for a folder outside the folders location.
  async function choose() {
    setPickError(null);
    try {
      const path = await invoke<string | null>("pick_folder");
      if (path) onStage(path);
    } catch (e) {
      setPickError(String(e));
    }
  }

  return (
    <>
      <FolderLocation options={options} error={optionsError} />
      {options &&
        (options.folders.length > 0 ? (
          <FolderPicker options={options} exclude={exclude} adding={adding} phone={phone} onPick={onStage} />
        ) : (
          <p className="muted">No folders in {options.location}.</p>
        ))}
      {optionsError && <p className="error">{optionsError}</p>}
      {/* The picker would open on the Mac's screen, so the phone has only the list. */}
      {!isRemote && (
        <button type="button" className="close choose-folder" disabled={adding} onClick={choose}>
          Choose folder…
        </button>
      )}
      {pickError && <p className="error">{pickError}</p>}
    </>
  );
}
