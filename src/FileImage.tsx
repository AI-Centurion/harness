import { useEffect, useState } from "react";
import { invoke } from "./transport";

// An image file picked in a file tree, read once by the Mac (src-tauri/src/commands/files.rs `read_file_image`) and
// again when `path` changes; an image needs no 2-second poll.
export function FileImage({ project, path, name }: { project: string; path: string; name: string }) {
  const [shown, setShown] = useState<{ url?: string; error?: string } | null>(null);
  useEffect(() => {
    let live = true;
    setShown(null);
    invoke<string>("read_file_image", { id: project, path }).then(
      (url) => live && setShown({ url }),
      (e) => live && setShown({ error: String(e) }),
    );
    return () => void (live = false);
  }, [project, path]);
  if (shown === null) return <p className="muted">Loading…</p>;
  if (shown.error !== undefined) return <p className="muted">{shown.error}</p>;
  return <img className="file-image" src={shown.url} alt={name} />;
}
