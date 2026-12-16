import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import breakPhoto from "../assets/break-bike-1.jpg";
import { BREAK_AFTER, BREAK_GAP, handsOn } from "./handsOn";

// Opens once the current run of use reaches BREAK_AFTER minutes; closing it starts the run again. After a skipped
// break, the next one shows a photo of a cyclist and sassier buttons.
export function BreakAlert() {
  useSyncExternalStore(handsOn.subscribe, handsOn.get);
  const dialog = useRef<HTMLDialogElement>(null);
  const [pushy, setPushy] = useState(false);
  const due = handsOn.run() >= BREAK_AFTER;
  useEffect(() => {
    if (!due || dialog.current?.open) return;
    setPushy(handsOn.skips() >= 1);
    dialog.current?.showModal();
  }, [due]);
  return (
    <dialog ref={dialog} className="connect" aria-labelledby="break-title" onClose={handsOn.takeBreak}>
      <h2 id="break-title">Take a break</h2>
      <p>You have been using Harness for {BREAK_AFTER / 60} hours without a pause of more than {BREAK_GAP} minutes.</p>
      {pushy && (
        <figure className="break-photo">
          <img src={breakPhoto} alt="A smiling cyclist in a helmet and sunglasses, standing with a bike on a sunny desert trail" />
          <figcaption>Look at this person. Outside. Healthy. Could be you...</figcaption>
        </figure>
      )}
      <div className="settings-row settings-actions">
        <button
          type="button"
          className="close"
          onClick={() => {
            handsOn.answer(false);
            dialog.current?.close();
          }}
        >
          {pushy ? "Don't sass me, robot!" : "Not now, I'm in the zone!"}
        </button>
        <button
          type="button"
          className="close"
          data-primary
          onClick={() => {
            handsOn.answer(true);
            dialog.current?.close();
          }}
        >
          {pushy ? "Fine! I'm going!" : "I took a break, thank you!"}
        </button>
      </div>
    </dialog>
  );
}
