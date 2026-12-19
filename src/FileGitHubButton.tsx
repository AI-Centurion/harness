import { useEffect, useState } from "react";
import { invoke } from "./transport";
import { GitHubIcon } from "./icons";
import { openLink } from "./util";

// The file's page on GitHub, asked once per file: null while asking, when its repository is not on GitHub, or on an error.
function useFileGitHubUrl(project: string, path: string) {
  const [url, setUrl] = useState<string | null>(null);
  useEffect(() => {
    setUrl(null);
    let live = true;
    invoke<string | null>("file_github_url", { id: project, path }).then(
      (u) => live && setUrl(u),
      () => {},
    );
    return () => void (live = false);
  }, [project, path]);
  return url;
}

// Opens the file viewer's file on GitHub; nothing shows for a file whose repository is not on GitHub.
export function FileGitHubButton({ project, path }: { project: string; path: string }) {
  const url = useFileGitHubUrl(project, path);
  if (!url) return null;
  return (
    <button className="file-github" aria-label="Open on GitHub" title="Open on GitHub" onClick={() => openLink(url)}>
      <GitHubIcon />
    </button>
  );
}
