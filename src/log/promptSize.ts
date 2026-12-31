// What an agent started with, as the back end counts it (queue/prompt_size.rs), and how the Raw prompt tab's ring
// shows it.

// One file or piece of text an agent started with: its name, size in characters and line count.
export type PromptSource = { name: string; characters: number; lines: number };

// An agent's sources, and whether they were saved as it started: false when counted from the files as they are now.
export type PromptSize = { sources: PromptSource[]; saved: boolean };

// The ring is full from this many characters, and red.
export const FULL_CHARACTERS = 40_000;
// Amber from this many characters.
export const AMBER_CHARACTERS = 20_000;

export type PromptSizeLevel = "green" | "amber" | "red";

export function promptSizeLevel(characters: number): PromptSizeLevel {
  if (characters >= FULL_CHARACTERS) return "red";
  return characters >= AMBER_CHARACTERS ? "amber" : "green";
}

// A character count in thousands, rounded up: 22,768 is "23k", 100 is "1k", 0 is "0".
export function shortCharacters(characters: number): string {
  return characters <= 0 ? "0" : `${Math.ceil(characters / 1000)}k`;
}

export function totals(sources: PromptSource[]) {
  return sources.reduce((t, s) => ({ characters: t.characters + s.characters, lines: t.lines + s.lines }), { characters: 0, lines: 0 });
}
