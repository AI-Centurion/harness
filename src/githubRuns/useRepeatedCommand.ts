import { useEffect, useState } from "react";
import { poll, UNREACHABLE } from "../transport";

// `cmd`'s answer to `args`, read now and again `ms` after each answer until `isFinal` says it will not change.
// undefined until the first answer; a failed read keeps the last answer beside its error.
export function useRepeatedCommand<T>(cmd: string, args: Record<string, unknown>, ms: number, isFinal: (answer: T) => boolean = () => false) {
  const [answer, setAnswer] = useState<T>();
  const [error, setError] = useState<string | null>(null);
  const key = JSON.stringify(args);
  useEffect(() => {
    let stopped = false;
    let timer: ReturnType<typeof setTimeout>;
    const loadLater = () => void (timer = setTimeout(load, ms));
    function load() {
      poll<T>(cmd, JSON.parse(key)).then(
        (newAnswer) => {
          if (stopped) return;
          setAnswer(newAnswer);
          setError(null);
          if (!isFinal(newAnswer)) loadLater();
        },
        (e) => {
          if (stopped) return;
          // The phone lost the Mac: the bar at the top says so.
          if (e !== UNREACHABLE) setError(String(e));
          loadLater();
        },
      );
    }
    load();
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  }, [cmd, key, ms]);
  return { answer, error };
}
