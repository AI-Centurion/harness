import { openLink, QUEUE_LINK } from "../util";

// On a pull request's row: it waits for deklonk item `item`; a click opens the item, not the pull request.
export function DeklonkMark({ item }: { item: number }) {
  const label = `Waiting for its deklonk ticket #${item}`;
  return (
    <span
      className="deklonk-mark"
      title={label}
      aria-label={label}
      role="link"
      onClick={(e) => {
        e.stopPropagation();
        openLink(`${QUEUE_LINK}${item}`);
      }}
    >
      #{item}
    </span>
  );
}
