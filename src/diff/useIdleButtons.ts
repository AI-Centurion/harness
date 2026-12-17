import { useState } from "react";

// The idle actions' own progress; kept above them so it survives a trip to the merge confirmation and back.
// `resolveAsked`: the head commit conflicts were last asked to be resolved on, so one press sends one request per commit;
// `resolveSent`: where that request went; `qualitySent`: what the Code quality menu's last press did.
export function useIdleButtons() {
  const [readying, setReadying] = useState(false);
  const [scheduling, setScheduling] = useState(false);
  const [resolveAsked, setResolveAsked] = useState("");
  const [resolveSent, setResolveSent] = useState("");
  const [qualitySent, setQualitySent] = useState("");
  return { readying, setReadying, scheduling, setScheduling, resolveAsked, setResolveAsked, resolveSent, setResolveSent, qualitySent, setQualitySent };
}
export type IdleButtons = ReturnType<typeof useIdleButtons>;
