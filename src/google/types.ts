// What the Google commands answer with (src-tauri/src/google/).
export type DriveKind = "doc" | "sheet" | "slides" | "folder" | "file";
// A file or folder in Google Drive. `owner`: who owns it, "you" for the user; null in a shared drive.
export type DriveItem = { id: string; name: string; kind: DriveKind; link: string; owner: string | null; opened_at: string | null };
export type GoogleStatus = { email: string | null };

export const DRIVE_KIND_NAMES: Record<DriveKind, string> = { doc: "Doc", sheet: "Sheet", slides: "Slides", folder: "Folder", file: "File" };
