import { useEffect, useRef, useState } from "react";
import { invoke } from "../../transport";

export type Instructions = ReturnType<typeof useInstructions>;

const IDLE_MS = 600;

// A project's instructions, null while they load (`loaded` is then undefined), stored after a pause in the typing.
export function useInstructions(projectId: string, loaded: string | undefined, setError: (e: string | null) => void) {
  const [text, setText] = useState<string | null>(null);
  // What the field shows, readable by a save that started before the last render, and what is stored.
  const shown = useRef<string | null>(null);
  const stored = useRef<string | null>(null);
  const idle = useRef<ReturnType<typeof setTimeout>>(undefined);
  // The last save asked for. Each waits for the one before, so an older one never lands on top of a newer one.
  const lastSave = useRef<Promise<boolean>>(Promise.resolve(true));

  const show = (value: string) => {
    shown.current = value;
    setText(value);
  };
  useEffect(() => {
    if (loaded === undefined) return;
    stored.current = loaded;
    show(loaded);
  }, [loaded]);

  async function store(): Promise<boolean> {
    const sent = shown.current;
    if (sent === stored.current) return true;
    try {
      await invoke("save_project_settings", { id: projectId, instructions: sent });
    } catch (e) {
      setError(String(e));
      return false;
    }
    stored.current = sent;
    return true;
  }

  // Stores what the field shows, without waiting for a pause; resolves to whether that worked.
  function saveNow(): Promise<boolean> {
    clearTimeout(idle.current);
    return (lastSave.current = lastSave.current.then(store));
  }

  function type(value: string) {
    clearTimeout(idle.current);
    setError(null);
    show(value);
    idle.current = setTimeout(saveNow, IDLE_MS);
  }

  function clear() {
    show("");
    return saveNow();
  }

  return { text, type, clear, saveNow };
}
