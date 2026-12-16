import { ios } from "./push";
import { type InstallPrompt } from "./installPrompt";

type HomeStepButtonsProps = {
  prompt: InstallPrompt | null;
  skipNotify: boolean;
  close: () => void;
  install: () => void;
  next: () => void;
};

export function HomeStepButtons({ prompt, skipNotify, close, install, next }: HomeStepButtonsProps) {
  return (
    <>
      <button type="button" className="close" onClick={close}>
        Skip
      </button>
      {!ios && prompt && (
        <button type="button" className="close" onClick={install}>
          Install
        </button>
      )}
      <button type="button" className="close" data-primary onClick={next}>
        {skipNotify ? "Done" : "Next"}
      </button>
    </>
  );
}
