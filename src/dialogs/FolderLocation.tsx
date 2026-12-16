import { type FolderOptions } from "./folderOptions";

export function FolderLocation({ options, error }: { options: FolderOptions | null; error: string | null }) {
  if (options)
    return (
      <p id="folder-location" className="muted repo-note">
        Folders in {options.location}
      </p>
    );
  if (error) return null;
  return (
    <p id="folder-location" className="muted repo-note">
      Loading folders…
    </p>
  );
}
