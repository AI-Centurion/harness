import { useEffect, useState } from "react";
import { invoke } from "../transport";
import { ZoomImage } from "../images";

// One of an item's images, read from the Mac.
export function QueueImage({ path, n }: { path: string; n: number }) {
  const [shown, setShown] = useState<{ url?: string; error?: string }>({});
  useEffect(() => {
    let live = true;
    invoke<string>("queue_image", { path }).then((url) => live && setShown({ url }), (e) => live && setShown({ error: String(e) }));
    return () => void (live = false);
  }, [path]);
  if (shown.url) return <ZoomImage src={shown.url} alt={`Image ${n}`} />;
  return <p className={shown.error ? "error" : "muted"}>{shown.error ? `Image ${n} not shown: ${shown.error}` : `Loading image ${n}…`}</p>;
}
