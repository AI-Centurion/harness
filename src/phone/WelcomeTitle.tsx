import { type RefObject } from "react";
import { type WelcomeStep } from "./welcomeSteps";

export function WelcomeTitle({ step, steps, title }: { step: WelcomeStep; steps: number; title: RefObject<HTMLHeadingElement | null> }) {
  const n = step === "home" ? 1 : steps;
  return (
    <h2 id="welcome-title" ref={title} tabIndex={-1}>
      {steps > 1 && <span className="welcome-step">{`Step ${n} of ${steps}`}</span>}
      {step === "home" ? "Add Harness to your home screen" : "Notifications"}
    </h2>
  );
}
