import { useRef, useState, useSyncExternalStore } from "react";
import { connection, WELCOME_KEY } from "../transport";
import { standalone } from "./push";
import { installFromWelcome } from "./installPrompt";
import { canSkipNotify, countWelcomeSteps, isWelcomeShown, type WelcomeStep } from "./welcomeSteps";
import { useWelcomeChecks } from "./useWelcomeChecks";
import { useFinishInHomeScreenApp } from "./useFinishInHomeScreenApp";
import { useShowModal } from "./useShowModal";
import { useFocusOnChange } from "./useFocusOnChange";
import { useTurnOnFromWelcome } from "./useTurnOnFromWelcome";
import { WelcomeTitle } from "./WelcomeTitle";
import { HomeStepText } from "./HomeStepText";
import { NotifyStepText } from "./NotifyStepText";
import { HomeStepButtons } from "./HomeStepButtons";
import { NotifyStepButtons } from "./NotifyStepButtons";

// Shown once per phone (and once more in an iPhone's Home Screen app, which has its own storage), and again after each
// new pairing: add Harness to the home screen, then turn on notifications. Closing it at any step, Escape included,
// skips the rest until the next pairing. Gone
// while "Can't connect" covers the app, and back at the step it was on once the Mac answers.
export function PhoneWelcome() {
  const reachable = useSyncExternalStore(connection.subscribe, connection.reachable);
  const [done, setDone] = useState(() => !!localStorage.getItem(WELCOME_KEY));
  const [step, setStep] = useState<WelcomeStep>(standalone ? "notify" : "home");
  const dialog = useRef<HTMLDialogElement>(null);
  const title = useRef<HTMLHeadingElement>(null);
  const finish = () => (localStorage.setItem(WELCOME_KEY, "1"), setDone(true));
  const close = () => dialog.current?.close();

  const { push, setPush, prompt, setPrompt } = useWelcomeChecks(done);
  const skipNotify = canSkipNotify(push);
  useFinishInHomeScreenApp(done, push, finish);
  const show = isWelcomeShown(done, reachable, push);
  useShowModal(show, dialog);
  useFocusOnChange(step, title);
  const turnOn = useTurnOnFromWelcome(setPush, close);
  if (!show) return null;

  const next = () => (skipNotify ? close() : setStep("notify"));
  const install = () => installFromWelcome(prompt!, setPrompt, next);

  return (
    <dialog ref={dialog} className="connect welcome" aria-labelledby="welcome-title" onClose={finish}>
      <WelcomeTitle step={step} steps={countWelcomeSteps(skipNotify)} title={title} />
      {step === "home" ? <HomeStepText prompt={prompt} /> : <NotifyStepText push={push} />}
      {turnOn.error && <p className="error">{turnOn.error}</p>}
      <div className="settings-row settings-actions">
        {step === "home" ? (
          <HomeStepButtons prompt={prompt} skipNotify={skipNotify} close={close} install={install} next={next} />
        ) : (
          <NotifyStepButtons push={push} busy={turnOn.busy} close={close} back={() => setStep("home")} turnOn={turnOn.run} />
        )}
      </div>
    </dialog>
  );
}
