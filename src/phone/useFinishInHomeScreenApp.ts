import { useEffect } from "react";
import { type PushState, standalone } from "./push";
import { canSkipNotify } from "./welcomeSteps";

// In the Home Screen app, with nothing left to offer, the welcome steps end without showing.
export function useFinishInHomeScreenApp(done: boolean, push: PushState, finish: () => void) {
  useEffect(() => {
    if (!done && push !== "loading" && standalone && canSkipNotify(push)) finish();
  }, [done, push]);
}
