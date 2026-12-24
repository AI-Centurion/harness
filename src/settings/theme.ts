// The color themes: Dark in styles/01-base.css, the others in its :root[data-theme] blocks (styles/01b to 01e).
// The ids match theme.rs THEMES, the default first. `background` fills the round sample in Settings.
export const THEMES = [
  { id: "dark", label: "Dark", background: "#1c1c1e" },
  { id: "light", label: "Light", background: "#ffffff" },
  { id: "solarized", label: "Solarized light", background: "#fdf6e3" },
  { id: "ember", label: "Ember (warm dark)", background: "#2a1c14" },
  { id: "contrast", label: "High contrast", background: "#000000" },
] as const;

const DEFAULT = THEMES[0].id;
// The last theme applied, kept so the next start draws its first frame in it before get_settings answers.
const STORAGE_KEY = "theme";

// Recolors the app with theme `id` (the default for one this version does not have), and keeps it for the next start.
export function applyTheme(id: string) {
  const theme = THEMES.some((t) => t.id === id) ? id : DEFAULT;
  const root = document.documentElement;
  root.dataset.theme = theme;
  try {
    localStorage.setItem(STORAGE_KEY, theme);
  } catch {}
  matchBrowserChrome(root);
}

// The phone's status bar and the browser's own controls take the colors of the theme on `root`.
function matchBrowserChrome(root: HTMLElement) {
  const style = getComputedStyle(root);
  document.querySelector('meta[name="theme-color"]')?.setAttribute("content", style.getPropertyValue("--bg").trim());
  document.querySelector('meta[name="color-scheme"]')?.setAttribute("content", style.colorScheme);
}

// Applies the theme the last start kept; called before the first render.
export function restoreTheme() {
  let saved: string | null = null;
  try {
    saved = localStorage.getItem(STORAGE_KEY);
  } catch {}
  applyTheme(saved ?? DEFAULT);
}
