import { useEffect, useState } from "react";
import { invoke, shown } from "../transport";

// The judge's verdict on an open pull request at head commit `head` (queue.rs `judge_prs`); `yes` merges it by itself.
type Verdict = { folder: string; number: number; head: string; yes: boolean; reason: string };

// The judge's verdicts, read every 5 s while the component that asks is shown.
export function useVerdicts() {
  const [verdicts, setVerdicts] = useState<Verdict[]>([]);
  useEffect(() => {
    let stopped = false;
    let timer: ReturnType<typeof setTimeout>;
    const load = () =>
      shown()
        .then(() => invoke<Verdict[]>("pr_verdicts"))
        .then((r) => !stopped && setVerdicts(r), () => {})
        .then(() => {
          if (!stopped) timer = setTimeout(load, 5000);
        });
    load();
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  }, []);
  return verdicts;
}
