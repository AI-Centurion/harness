import { type Cold, type Session } from "./types";

// The idle sessions of the last sessions poll, by pane, so every send button can warn without new props.
let coldPanes = new Map<string, Cold>();
export function noteCold(sessions: Session[]) {
  coldPanes = new Map(
    sessions.flatMap((s) => (s.tmuxPane && s.cold ? [[s.tmuxPane, s.cold] as const] : [])),
  );
}
export function coldNote({ minutes, tokens }: Cold) {
  const idle = minutes < 48 * 60 ? `${Math.floor(minutes / 60)} h` : `${Math.floor(minutes / (24 * 60))} days`;
  return `Idle ${idle}; the next message re-sends about ${(Math.round(tokens / 10000) * 10000).toLocaleString("en-US")} tokens.`;
}
// The warning before a send to an idle session with a large context, shown by ColdDialog; one at a time.
export let coldAsk: { id: number; cold: Cold; answer: (send: boolean) => void } | null = null;
let coldAsks = 0;
export const coldListeners = new Set<() => void>();
// Resolves true to send: at once when the pane is not idle, else once the user chooses.
export function confirmCold(pane: string | null | undefined): Promise<boolean> {
  const cold = pane ? coldPanes.get(pane) : undefined;
  if (!cold) return Promise.resolve(true);
  coldAsk?.answer(false);
  return new Promise((resolve) => {
    coldAsk = {
      id: ++coldAsks,
      cold,
      answer: (send) => {
        coldAsk = null;
        coldListeners.forEach((l) => l());
        resolve(send);
      },
    };
    coldListeners.forEach((l) => l());
  });
}
