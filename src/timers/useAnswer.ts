import { useEffect, useState } from "react";
import { invoke } from "../transport";

// What the Mac answers to `command`, asked once per set of arguments: null while it is asked, or not asked when `args`
// is null. An error is in `error`.
export function useAnswer<T>(command: string, args: Record<string, unknown> | null): { answer: T | null; error: string | null } {
  const [result, setResult] = useState<{ asked: string; answer: T | null; error: string | null } | null>(null);
  const asked = args && JSON.stringify(args);
  useEffect(() => {
    if (asked === null) return;
    let stopped = false;
    invoke<T>(command, JSON.parse(asked)).then(
      (answer) => !stopped && setResult({ asked, answer, error: null }),
      (e) => !stopped && setResult({ asked, answer: null, error: String(e) }),
    );
    return () => {
      stopped = true;
    };
  }, [command, asked]);
  return result && result.asked === asked ? result : { answer: null, error: null };
}
