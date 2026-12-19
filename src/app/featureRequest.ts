import type { Dispatch, MutableRefObject, SetStateAction } from "react";
import { invoke } from "../transport";
import type { QueueItem } from "../util";
import type { View } from "../util/view";

type Setter<T> = Dispatch<SetStateAction<T>>;

type Deps = {
  load: (quiet?: boolean) => unknown;
  briefNext: MutableRefObject<number | null>;
  setAllQueue: Setter<QueueItem[]>;
  setSelectedId: Setter<string | null>;
  setView: Setter<View | null>;
  setBriefId: Setter<number | null>;
  setShowBrief: Setter<boolean>;
  setQueueError: Setter<string | null>;
  closeNav: () => void;
};

// The version line's plus button: starts a feature-request conversation in the hidden System project (made on first
// use, so the project list loads again) and opens it there, whether the sidebar lists System or not.
export function featureRequest(d: Deps) {
  return async () => {
    try {
      const item = await invoke<QueueItem>("start_feature_request");
      d.setQueueError(null);
      d.setAllQueue((w) => [...w, item]);
      await d.load(true);
      // The selection change closes the brief unless it is the next one.
      d.briefNext.current = item.id;
      d.setSelectedId(item.project_id);
      d.setView(null);
      d.setBriefId(item.id);
      d.setShowBrief(false);
      d.closeNav();
    } catch (e) {
      d.setQueueError(String(e));
    }
  };
}
