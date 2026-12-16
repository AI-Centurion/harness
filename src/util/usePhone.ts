import { useSyncExternalStore } from "react";
import { phoneLayout } from "./layout";

// Whether the window has the phone layout, following changes: the chat moves between the queue and a drawer.
export const usePhone = () =>
  useSyncExternalStore(
    (changed) => (phoneLayout.addEventListener("change", changed), () => phoneLayout.removeEventListener("change", changed)),
    () => phoneLayout.matches,
  );
