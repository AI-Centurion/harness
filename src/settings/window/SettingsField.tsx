import { type ReactNode } from "react";

// A form's field: its label beside its control, or above it on the phone.
export function SettingsField({ label, children }: { label: string; children: ReactNode }) {
  return (
    <label className="settings-field">
      <span>{label}</span>
      {children}
    </label>
  );
}
