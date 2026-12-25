import { useEffect, useRef } from "react";
import { FollowControls, usePresenter } from "./FollowControls";
import { PointerLayer } from "./PointerLayer";

const RAISE_MS = 250;
const openDialogs = () => document.querySelectorAll("dialog[open], dialog[data-followed]").length;

// Over the page while someone in the open chat presents: who it is, and everyone's cursors and lines.
export function FollowLayer() {
  return usePresenter() ? <Layer /> : null;
}

function Layer() {
  const layer = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const raise = () => (layer.current?.hidePopover?.(), layer.current?.showPopover?.());
    let dialogs = openDialogs();
    raise();
    // A dialog opened since is above the layer until the layer is opened again.
    const timer = setInterval(() => {
      const open = openDialogs();
      if (open > dialogs) raise();
      dialogs = open;
    }, RAISE_MS);
    return () => clearInterval(timer);
  }, []);
  return (
    <div ref={layer} popover="manual" className="follow-layer">
      <PointerLayer />
      <FollowControls />
    </div>
  );
}
