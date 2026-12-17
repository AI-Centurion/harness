import { openLink, QUEUE_LINK } from "../util";

// On a pull request's row: it waits for code-quality item `item`; a click opens the item, not the pull request.
export function QualityMark({ item }: { item: number }) {
  const label = `Waiting for its code quality ticket #${item}`;
  return (
    <span
      className="quality-mark"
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
