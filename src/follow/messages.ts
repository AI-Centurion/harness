// What a page and the Mac send each other in a chat's follow session (src-tauri/src/follow/messages.rs).
import { type View } from "../util";

// Someone who has the chat open. `color` counts up from 0 in the order they joined.
export type Person = { id: number; name: string; color: number; following: boolean };

// What fills the presenter's window. Guests get it only when each part is one they may see (follow/guest_page.rs).
export type Page = {
  project: string | null;
  view: View | null;
  brief: number | null;
  showBrief: boolean;
  archived: number | null;
  archivedDeleted?: true;
  // The tmux session shown in place of a transcript.
  terminal?: string;
  dialog?: PageDialog;
};
export type PageDialog =
  | { kind: "project"; dialog: { kind: string; id: string; tab?: string } }
  | { kind: "newItem"; talk: boolean }
  | { kind: "deleteItem" | "archiveItem"; item: number }
  | { kind: "settings" | "switcher" | "other" };

// A part of the screen beside or inside the page, such as an open menu or how far a list is scrolled. `project`: ""
// for a part only the owner has (the sidebar); left out, the part belongs to the page and goes with it.
export type ScreenState = { value: unknown; project?: string };

// A place on the screen that is the same thing in every window: an element (anchors.ts) and how far across and down it.
export type Position = { anchor: string; x: number; y: number; project?: string };
export type Line = { id: number; points: Position[] };
export type Pointer = { from: number; cursor?: Position | null; lines?: Line[] };

export type FromMac = {
  people?: Person[];
  you?: number;
  presenter?: number | null;
  view?: { page_number: number; page: Page | null; states: Record<string, unknown> };
  hidden?: true;
  pointers?: Pointer[];
  page_number?: number;
};
