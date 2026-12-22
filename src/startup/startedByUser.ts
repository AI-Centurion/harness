// The Mac app sets this before the page loads (src-tauri/src/startup_animation.rs), unless an update restarted it.
declare global {
  interface Window {
    __HARNESS_STARTED_BY_USER__?: boolean;
  }
}

// Whether this page is the first of a start the user made. The flag stays set while the app runs, so a reload of the
// page is told apart by how the page was opened.
export function startedByUser() {
  const [navigation] = performance.getEntriesByType("navigation") as PerformanceNavigationTiming[];
  return window.__HARNESS_STARTED_BY_USER__ === true && navigation?.type !== "reload";
}
