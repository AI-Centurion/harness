// Production quality switches an older version kept in the window's storage move into the database once: each id leaves
// the stored list as soon as it is saved, and the key goes when none is left.
import { expect, test } from "vitest";
import { render, waitFor } from "@testing-library/react";
import App from "../App";
import { PRODUCTION_QUALITY_KEY } from "./storedSelection";
import { project, serve } from "./App.helpers";

test("the stored production quality switches are saved to the database, and only the ones that failed stay stored", async () => {
  localStorage.setItem(PRODUCTION_QUALITY_KEY, JSON.stringify(["p1", "p2", "p3"]));
  const saved: unknown[] = [];
  serve({
    projects: [project("p1", "Alpha"), project("p2", "Beta"), project("p3", "Gamma")],
    more: {
      set_project_production: (args) => {
        saved.push(args);
        if (args.id === "p2") throw new Error("Database locked");
        return null;
      },
    },
  });
  render(<App />);
  await waitFor(() => expect(saved).toHaveLength(3));
  expect(saved).toEqual([
    { id: "p1", production: true },
    { id: "p2", production: true },
    { id: "p3", production: true },
  ]);
  await waitFor(() => expect(localStorage.getItem(PRODUCTION_QUALITY_KEY)).toBe('["p2"]'));
});

test("the key goes once every stored switch is saved", async () => {
  localStorage.setItem(PRODUCTION_QUALITY_KEY, JSON.stringify(["p1"]));
  serve({ projects: [project("p1", "Alpha")], more: { set_project_production: () => null } });
  render(<App />);
  await waitFor(() => expect(localStorage.getItem(PRODUCTION_QUALITY_KEY)).toBeNull());
});
