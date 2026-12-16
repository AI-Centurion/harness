import { ios } from "./push";
import { type InstallPrompt } from "./installPrompt";
import { IosHomeScreenSteps } from "./IosHomeScreenSteps";

export function HomeStepText({ prompt }: { prompt: InstallPrompt | null }) {
  if (ios) return <IosHomeScreenSteps />;
  if (prompt) return <p>Install Harness on this phone so it opens from an icon on your home screen, like an app.</p>;
  return <p>To open Harness from an icon on your home screen, choose Install app or Add to Home Screen in this browser's menu.</p>;
}
