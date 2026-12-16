import { type PushState } from "./push";

export function NotifyStepText({ push }: { push: PushState }) {
  return (
    <>
      <p>
        Harness can tell you on this phone when an agent working on a project asks you a question, and when a pull request
        you wrote or review opens or its checks fail or pass.
      </p>
      <p>Nothing else sends one, so routine work in your projects stays quiet.</p>
      {push === "home-screen" ? (
        <p>On an iPhone, notifications work only in Harness opened from the Home Screen. Add it there first, then turn them on in the Home Screen app.</p>
      ) : push === "blocked" ? (
        <p>Notifications are blocked for this page. Allow them in the phone's settings, then turn them on in Settings in Harness.</p>
      ) : (
        <p>You can turn them on or off later in Settings.</p>
      )}
    </>
  );
}
