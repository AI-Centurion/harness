export type UpdateReport = {
  // The running version.
  version: string;
  status:
    | { state: "unchecked" | "up_to_date" | "dev" }
    // Not downloaded yet. notes: what is new in each version after the running one, newest first; empty when the
    // releases say nothing. failed: why the last click could not finish. waiting: why it could not start yet (the
    // download is not uploaded); another click, or the automatic update, tries again.
    | { state: "available"; version: string; notes: ReleaseNotes[]; failed: string | null; waiting: string | null }
    // After a click on the upgrade button. downloaded of size bytes; size is null when GitHub does not list it.
    | { state: "updating"; version: string; downloaded: number; size: number | null }
    | { state: "restarting"; version: string };
};

// published: an ISO date, only in the About dialog's list. items is empty for releases before 0.4.0, which the dialog leaves out.
// latest: only on a group made by byMinor, the newest real version in it (the group's own version is the .0 tag, which may never have been published).
export type ReleaseNotes = { version: string; items: NoteItem[]; published?: string; latest?: string };
// One change: its pull request title, and the GitHub login of whoever made it in a fork (Item in update/item.rs).
export type NoteItem = { text: string; contributor?: string };
