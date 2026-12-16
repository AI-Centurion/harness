import { openLink } from "../util";
import { MonitorIcon } from "../icons";

// A button for each address an agent left running in the background for you to look at (sessions.rs
// `BackgroundTasks`), after its row's name; each opens its address in the browser. Beside the row's button, not in it,
// so a click opens the address without selecting the row.
export function PreviewButtons({ urls = [] }: { urls?: string[] }) {
  return urls.map((url) => (
    <button key={url} className="preview" aria-label={`Open ${url}`} title={`Left running for you to look at: ${url}`} onClick={() => openLink(url, true)}>
      <MonitorIcon />
    </button>
  ));
}
