import { type ReleaseNotes } from "./types";
import { ReleaseColumns } from "./ReleaseColumns";

export function ReleaseNotesBody({ error, notes }: { error: string | null; notes: ReleaseNotes[] | undefined }) {
  if (error) return <p className="error">Could not load the release notes: {error}</p>;
  if (!notes) return <p className="muted">Loading release notes…</p>;
  if (!notes.length) return <p className="muted">No release notes yet.</p>;
  return <ReleaseColumns notes={notes} />;
}
