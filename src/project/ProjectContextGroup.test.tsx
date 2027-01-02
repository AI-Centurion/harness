import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import { ProjectContextGroup } from "./ProjectContextGroup";

afterEach(cleanup);

test("removing a context says what stays: the folder, or the document in Google Drive", () => {
  const trees = { expandLabel: (_path: string, name: string) => name, fileTree: () => null };
  render(<ProjectContextGroup project="p" contexts={["/code/app", "/home/projects/p/google-drive/Plan"]} folderRepos={{}} trees={trees as never} onRemove={() => {}} />);
  expect(screen.getByRole("button", { name: "Remove app from this project's context (the folder stays on disk)" })).toBeTruthy();
  expect(screen.getByRole("button", { name: "Remove Plan from this project's context (the document stays in Google Drive)" })).toBeTruthy();
});
