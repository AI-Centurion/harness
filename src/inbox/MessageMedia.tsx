import { useEffect, useState } from "react";
import { invoke } from "../transport";
import { KIND_NAMES, type Message } from "./types";

// Files already fetched in this window, by message.
const fetched = new Map<number, string>();

// A message's photo or sticker, its voice note or video behind a button, or the name of its document.
export function MessageMedia({ message: m, onLoad }: { message: Message; onLoad: () => void }) {
  const [url, setUrl] = useState(fetched.get(m.id));
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const isPicture = m.kind === "image" || m.kind === "sticker";
  const load = () => {
    setLoading(true);
    setError(null);
    invoke<string>("inbox_attachment", { message: m.id })
      .then(
        (u) => (fetched.set(m.id, u), setUrl(u)),
        (e) => setError(String(e)),
      )
      .finally(() => setLoading(false));
  };
  useEffect(() => {
    if (isPicture && !url) load();
  }, [m.id]);

  if (m.kind === "text" || m.kind === "other") return null;
  if (m.kind === "document") return <span className="inbox-file">📄 {m.file_name || "Document"}</span>;
  if (url && isPicture) return <img className={m.kind} src={url} alt={KIND_NAMES[m.kind]} onLoad={onLoad} />;
  if (url && m.kind === "audio") return <audio controls autoPlay src={url} />;
  if (url) return <video controls src={url} onLoadedMetadata={onLoad} />;
  return (
    <span className="inbox-file">
      <button disabled={loading} onClick={load}>
        {loading ? "Loading…" : m.kind === "audio" ? "▶ Voice note" : KIND_NAMES[m.kind]}
      </button>
      {error && <span className="muted"> {error}</span>}
    </span>
  );
}
