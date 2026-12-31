import { useEffect, useState } from "react";
import { invoke } from "../transport";
import { FULL_CHARACTERS, promptSizeLevel, shortCharacters, type PromptSize } from "./promptSize";

// The size of what item `itemId`'s agent started with (`prompt_size`), or null until the answer comes, when it fails,
// or with no item.
export function usePromptSize(itemId: number | undefined): PromptSize | null {
  const [size, setSize] = useState<PromptSize | null>(null);
  useEffect(() => {
    setSize(null);
    if (itemId === undefined) return;
    invoke<PromptSize>("prompt_size", { itemId }).then(
      (s) => setSize(Array.isArray(s?.sources) ? s : null),
      () => setSize(null),
    );
  }, [itemId]);
  return size;
}

// A small ring that fills to 40,000 characters, green, amber or red, and the total characters in thousands over it.
export function PromptSizeDonut({ characters }: { characters: number }) {
  const filled = Math.min(characters / FULL_CHARACTERS, 1) * 100;
  return (
    <span className={`prompt-size ${promptSizeLevel(characters)}`} aria-hidden="true">
      {/* r gives a circumference of 100, so the dash length is the percentage filled. */}
      <svg viewBox="0 0 36 36">
        <circle cx="18" cy="18" r="15.915" className="prompt-size-track" />
        {filled > 0 && <circle cx="18" cy="18" r="15.915" className="prompt-size-fill" strokeDasharray={`${filled} ${100 - filled}`} strokeDashoffset="25" />}
      </svg>
      <span className="prompt-size-total">{shortCharacters(characters)}</span>
    </span>
  );
}
