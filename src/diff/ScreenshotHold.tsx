import { MarkIcon } from "./MarkIcon";

const HOLD = "Automatic merge held: the description shows no screenshot of the interface change and gives no valid reason";

// Why Harness does not merge a pull request by itself yet (harness-core git/screenshots.rs), beside its merge buttons.
export const ScreenshotHoldNote = () => <span className="muted">{HOLD}</span>;

// The same as a mark in the list of pull requests: a camera.
export const ScreenshotHoldMark = () => (
  <MarkIcon tone="failed" label={HOLD} tooltip={HOLD} path="M1 3.5h2.5l1-1.5h3l1 1.5H11v6.5H1zM4.3 6.6a1.7 1.7 0 1 0 3.4 0a1.7 1.7 0 1 0-3.4 0" />
);
