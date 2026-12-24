// Settings → Theme: picking a theme recolors the app at once, saves it, and is kept for the next start.
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { useState } from "react";
import { beforeEach, expect, test, vi } from "vitest";
import { ThemeSetting } from "./ThemeSetting";
import { restoreTheme, THEMES } from "./theme";
import { type Settings } from "./types";

function Picker({ theme }: { theme: string }) {
  const [settings, setSettings] = useState({ theme } as Settings);
  const save = async (change: Partial<Settings>) => {
    setSettings((s) => ({ ...s, ...change }));
    return true;
  };
  return <ThemeSetting settings={settings} save={save} />;
}

const chosen = () => screen.getByRole("button", { pressed: true }).getAttribute("aria-label");
const choose = (label: string) => fireEvent.click(screen.getByRole("button", { name: label }));

beforeEach(() => {
  localStorage.clear();
  delete document.documentElement.dataset.theme;
});

test("picking a theme applies it, saves it, and the next start opens in it", async () => {
  vi.mocked(invoke).mockResolvedValue(undefined);
  render(<Picker theme="dark" />);
  choose("Light");
  expect(document.documentElement.dataset.theme).toBe("light");
  expect(chosen()).toBe("Light");
  expect(vi.mocked(invoke)).toHaveBeenCalledWith("set_theme", { theme: "light" });
  delete document.documentElement.dataset.theme;
  restoreTheme();
  expect(document.documentElement.dataset.theme).toBe("light");
});

test("a theme the back end refuses goes back to the one before, with the error shown", async () => {
  vi.mocked(invoke).mockRejectedValue("Unknown theme");
  render(<Picker theme="ember" />);
  choose(THEMES.find((t) => t.id === "contrast")!.label);
  expect(await screen.findByText("Unknown theme")).toBeTruthy();
  await waitFor(() => expect(document.documentElement.dataset.theme).toBe("ember"));
  expect(chosen()).toBe("Ember (warm dark)");
});

test("a start with no theme kept, or one this version lacks, opens in Dark", () => {
  restoreTheme();
  expect(document.documentElement.dataset.theme).toBe("dark");
  localStorage.setItem("theme", "neon");
  restoreTheme();
  expect(document.documentElement.dataset.theme).toBe("dark");
});
