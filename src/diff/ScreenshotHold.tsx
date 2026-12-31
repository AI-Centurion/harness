// Also the hover text of the mark in the list of pull requests (project/PrMark.tsx).
export const SCREENSHOT_HOLD = "Automatic merge held: the description shows no screenshot of the interface change and gives no valid reason";

// Why Harness does not merge a pull request by itself yet (harness-core git/screenshots.rs), under its buttons.
export const ScreenshotHoldNote = () => <p className="muted">{SCREENSHOT_HOLD}</p>;
