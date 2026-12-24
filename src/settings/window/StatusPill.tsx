import { type ReactNode } from "react";
import { type Tone, toneStyle } from "./SettingsCard";

// The state of something in one or two words, such as "Connected", in that state's color.
export function StatusPill({ tone, children }: { tone: Tone; children: ReactNode }) {
  return (
    <span className="status-pill" style={toneStyle(tone)}>
      {children}
    </span>
  );
}
