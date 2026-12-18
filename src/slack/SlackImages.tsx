import { LoadedImage } from "../markdown";
import { invoke } from "../transport";
import { type SlackFile } from "./types";

// The images attached to a Slack message, downloaded through the Mac the first time (`slack_image`), in the chat's
// image style: a click opens one full-window.
export function SlackImages({ thread, files }: { thread: number; files: SlackFile[] }) {
  if (!files.length) return null;
  return (
    <div className="log-images">
      {files.map((f) => (
        <LoadedImage key={f.id} cacheKey={`slack:${f.id}`} load={() => invoke<string>("slack_image", { id: thread, file: f.id })} alt={f.name} />
      ))}
    </div>
  );
}
