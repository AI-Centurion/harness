import { render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { OvernightSetting } from "./OvernightSetting";
import { type Settings } from "./types";

const slider = () => screen.getByRole("slider", { hidden: true, name: "Weekly usage limit for overnight work" }) as HTMLInputElement;

test("a threshold of 0% is shown as 0%, on a slider from 0 to 100", () => {
  const settings = { overnight_enabled: true, overnight_threshold: 0 } as Settings;
  render(<OvernightSetting settings={settings} save={vi.fn()} saveWhenIdle={vi.fn()} />);
  expect([slider().min, slider().max, slider().value, slider().disabled]).toEqual(["0", "100", "0", false]);
  expect(slider().parentElement!.textContent).toBe("0% of weekly usage");
});
