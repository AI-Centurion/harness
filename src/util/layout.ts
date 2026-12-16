import { isRemote } from "../transport";

// The phone layout (see styles.css) shows the main area full-screen, with the sidebar as a drawer over it.
export const phoneLayout = matchMedia("(max-width: 700px)");

// Desktop queue widths below which it shows the grid, then one column, then hides (closing when let go).
export const QUEUE_BREAKS = { grid: 380, oneCol: 260, hide: 160 };
// The sidebar holds its minimum width while dragged down to the hide width, and closes below it. The minimum fits
// the Pull requests heading (its words, "Group:" with its dropdown, its icon) on one line, which takes 312px.
export const SIDEBAR_BREAKS = { min: 320, hide: 160 };

// Whether the app runs on the desktop, where focusing a text field is fine; a phone would open its keyboard.
export const onDesktop = () => !isRemote && !phoneLayout.matches;
