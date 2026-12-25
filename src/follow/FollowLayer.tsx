import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { FollowControls, usePresenter } from "./FollowControls";
import { PointerLayer } from "./PointerLayer";

const RAISE_MS = 250;
const openDialogs = () => [...document.querySelectorAll<HTMLElement>("dialog[open], dialog[data-followed]")];
// The page behind a modal dialog cannot be clicked, so while this person has one open the layer is inside it.
const layerHost = () => openDialogs().filter((d) => d.dataset.followed === undefined).at(-1) ?? document.body;

// Over the page while someone in the open chat presents: who it is, and everyone's cursors and lines.
export function FollowLayer() {
  return usePresenter() ? <Layer /> : null;
}

function Layer() {
  const layer = useRef<HTMLDivElement>(null);
  const [host, setHost] = useState(layerHost);
  useEffect(() => {
    const raise = () => (layer.current?.hidePopover?.(), layer.current?.showPopover?.());
    let dialogs = openDialogs().length;
    raise();
    // A dialog opened since is above the layer until the layer is opened again.
    const timer = setInterval(() => {
      const open = openDialogs().length;
      if (open > dialogs) raise();
      dialogs = open;
      setHost(layerHost);
    }, RAISE_MS);
    return () => clearInterval(timer);
  }, [host]);
  return createPortal(
    <div ref={layer} popover="manual" className="follow-layer">
      <PointerLayer />
      <FollowControls />
    </div>,
    host,
  );
}
