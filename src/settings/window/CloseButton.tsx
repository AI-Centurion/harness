import { SettingsIcon } from "./SettingsIcon";

// The × at the top right of a settings window.
export function CloseButton({ close }: { close: () => void }) {
  return (
    <button type="button" className="settings-icon-button" aria-label="Close" title="Close" onClick={close}>
      <SettingsIcon name="close" />
    </button>
  );
}
