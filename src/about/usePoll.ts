import { useEffect } from "react";
import { poll } from "../transport";

// Asks for cmd now and every ms after, but not while the page is hidden, so a phone in a pocket does not wake its radio.
export function usePoll<T>(cmd: string, ms: number, onAnswer: (answer: T) => void, onError: (e: unknown) => void) {
  useEffect(() => {
    const load = () => document.hidden || poll<T>(cmd).then(onAnswer, onError);
    load();
    const timer = setInterval(load, ms);
    return () => clearInterval(timer);
  }, [cmd, ms]);
}
