import { expect, test, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { FoldersColumn } from "./FoldersColumn";
import type { Adding } from "./useAdding";

// On a phone, which has no folder picker.
vi.mock("../transport", () => ({ isRemote: true, invoke: vi.fn(async () => [{ location: "/src", folders: [], error: null }]) }));

test("on a phone the folders column lists the places but offers no Add a place", async () => {
  const adding: Adding = { add: vi.fn(), added: [], dependabot: true, setDependabot: vi.fn(), stateOf: () => undefined };
  render(<FoldersColumn adding={adding} />);
  expect(await screen.findByRole("region", { name: "/src" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: "+ Add a place" })).toBeNull();
});
