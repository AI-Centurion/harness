import { RepoImage } from "../markdown";

export function ImageVersion({ caption, ...file }: { caption: string; cwd: string; reference: string; path: string }) {
  return (
    <figure>
      {caption && <figcaption className="muted">{caption}</figcaption>}
      <RepoImage {...file} alt={file.path} />
    </figure>
  );
}
