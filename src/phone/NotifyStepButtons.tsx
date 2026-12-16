import { type PushState } from "./push";

type NotifyStepButtonsProps = { push: PushState; busy: boolean; close: () => void; back: () => void; turnOn: () => void };

export function NotifyStepButtons({ push, busy, close, back, turnOn }: NotifyStepButtonsProps) {
  if (push === "home-screen")
    return (
      <>
        <button type="button" className="close" onClick={back}>
          Back
        </button>
        <button type="button" className="close" data-primary onClick={close}>
          Done
        </button>
      </>
    );
  if (push === "off")
    return (
      <>
        <button type="button" className="close" disabled={busy} onClick={close}>
          Not now
        </button>
        <button type="button" className="close" disabled={busy} data-primary onClick={turnOn}>
          Turn on notifications
        </button>
      </>
    );
  return (
    push === "blocked" && (
      <button type="button" className="close" data-primary onClick={close}>
        Done
      </button>
    )
  );
}
