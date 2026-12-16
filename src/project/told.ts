// Folder and pull request number -> the head commit whose failed checks (conflicts) were last queued for fixing, so
// the 5 s poll adds one item per push. Entries go once their pull request leaves the list.
export const CHECKS_TOLD_KEY = "checksTold";
export const CONFLICTS_TOLD_KEY = "conflictsTold";
const loadTold = (k: string): Record<string, string> => {
  try {
    const v = JSON.parse(localStorage.getItem(k) ?? "{}");
    return v && typeof v === "object" && !Array.isArray(v) ? v : {};
  } catch {
    return {};
  }
};
export const checksTold = loadTold(CHECKS_TOLD_KEY);
export const conflictsTold = loadTold(CONFLICTS_TOLD_KEY);
