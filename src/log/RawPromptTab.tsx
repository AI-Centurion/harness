import { useId } from "react";
import { PromptSizeDonut } from "./PromptSizeDonut";
import { PromptSizeList, type TrimmedSize } from "./PromptSizeList";
import { totals, type PromptSize } from "./promptSize";

type Props = { selected: boolean; disabled: boolean; title?: string; onClick: () => void; size: PromptSize | null; trimmed: TrimmedSize | null };

// An agent's Raw prompt tab: its name, then the size of what the agent started with as a ring and a character total,
// with the list of sources in a tooltip on hovering the ring, or on keyboard focus. The tooltip sits beside the tab, not
// in it, so the tab holds no other control; it carries the tab's `title` too, and so does the name, so hovering the
// name still shows it without a second tip over the ring. Until the size comes, or when
// it fails, the tab is its name alone.
export function RawPromptTab({ selected, disabled, title, onClick, size, trimmed }: Props) {
  const id = useId();
  const sum = size && totals(size.sources);
  return (
    <span className="raw-prompt-tab">
      <button role="tab" aria-selected={selected} disabled={disabled} title={size ? undefined : title} aria-describedby={size ? `${id}-figures` : undefined} onClick={onClick}>
        <span title={size ? title : undefined}>Raw prompt</span>
        {sum && <PromptSizeDonut characters={sum.characters} />}
      </button>
      {size && sum && (
        <>
          <span id={`${id}-figures`} hidden>
            Starting prompt: {sum.characters.toLocaleString()} characters, {sum.lines.toLocaleString()} lines{size.saved ? "" : ", counted from the files as they are now"}
          </span>
          <PromptSizeList id={`${id}-list`} size={size} trimmed={trimmed}>
            {title && <p>{title}</p>}
          </PromptSizeList>
        </>
      )}
    </span>
  );
}
