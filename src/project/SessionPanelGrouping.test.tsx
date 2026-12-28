import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { backend, id, folder, pr, panel, prList, heading, prErrors } from "./SessionPanel.helpers";

test("the grouping is chosen on the heading, saved per project, and read back", async () => {
  const [a, b] = [folder("alpha"), folder("beta")];
  backend({
    pull_requests: ({ cwd }) =>
      cwd === a
        ? [pr(1, { headRefName: "shared", files: ["x.ts"] }), pr(2, { files: ["x.ts"] })]
        : [pr(3, { headRefName: "shared", files: ["x.ts"] }), pr(4, { files: ["y.ts"] })],
  });
  const first = panel({ cwds: [a, b] });
  await screen.findByText("#3 shared");
  await screen.findByText("#1 shared");
  const select = () => screen.getByRole("combobox", { name: "Group pull requests by" }) as HTMLSelectElement;
  const choose = (value: string) => fireEvent.change(select(), { target: { value } });
  expect(Array.from(select().options).map((o) => o.textContent)).toEqual(["Conflicts", "Repo", "Branch name"]);
  expect(select().value).toBe("files");
  // The same path in two repos is not shared.
  expect(prList()).toEqual(["[alpha]", "[Shared files]", "#1 shared", "#2 b2", "[beta]", "[No shared files]", "#3 shared", "#4 b4"]);
  expect(screen.getAllByText("Shared files")[0].closest("li")!.className).toBe("item pr-branch pr-group");
  expect(screen.getByText("alpha", { selector: ".pr-branch .label" }).closest("li")!.className).toBe("item pr-branch pr-repo");
  choose("repo");
  expect(select().value).toBe("repo");
  expect(prList()).toEqual(["[alpha]", "#1 shared", "#2 b2", "[beta]", "#3 shared", "#4 b4"]);
  expect(localStorage.getItem(`${id}/prGrouping`)).toBe("repo");
  choose("branch");
  expect(prList()).toEqual(["[shared]", "alpha #1 shared", "beta #3 shared", "[Not grouped]", "alpha #2 b2", "beta #4 b4"]);
  // Choosing from the dropdown does not fold the group.
  expect(heading("Pull requests")).toBeTruthy();
  first.unmount();
  panel({ cwds: [a, b] });
  await screen.findByText("alpha #1 shared");
  expect(select().value).toBe("branch");
});

test.each(["mergeable", "bogus"])("a saved grouping of %s opens in Conflicts", async (saved) => {
  localStorage.setItem(`${id}/prGrouping`, saved);
  backend({ pull_requests: () => [pr(1)] });
  panel();
  await screen.findByText("#1 b1");
  expect((screen.getByRole("combobox", { name: "Group pull requests by" }) as HTMLSelectElement).value).toBe("files");
  expect(localStorage.getItem(`${id}/prGrouping`)).toBe("files");
});

test("a pull request hidden by only mine makes no file shared", async () => {
  backend({
    pull_requests: () => [pr(1, { files: ["x.ts"] }), pr(2, { involved: false, files: ["x.ts"] }), pr(3, { files: ["y.ts"] })],
  });
  panel();
  await screen.findByText("#1 b1");
  expect(prList()).toEqual(["[No shared files]", "#1 b1", "#3 b3"]);
  fireEvent.click(screen.getByText("Show all"));
  expect(prList()).toEqual(["[No shared files]", "#3 b3", "[Shared files]", "#1 b1", "#2 b2"]);
});

test("the heading's warning names the folders that gave each pull request error", async () => {
  const [a, b, c] = [folder("alpha"), folder("beta"), folder("gamma")];
  backend({
    pull_requests: ({ cwd }) => {
      throw cwd === c ? "gh failed" : "rate limit";
    },
  });
  panel({ cwds: [a, b, c] });
  await waitFor(() => expect(prErrors()).toEqual(["alpha, beta rate limit", "gamma gh failed"]));
  expect(screen.getByRole("button", { name: "Pull request errors" })).toBeTruthy();
  expect(screen.queryByText("Loading…")).toBeNull();
});

test("the heading's warning goes once the folder answers", async () => {
  let fail = true;
  backend({
    pull_requests: () => {
      if (fail) throw "offline";
      return [pr(1)];
    },
  });
  vi.useFakeTimers({ shouldAdvanceTime: true });
  try {
    panel();
    await waitFor(() => expect(prErrors()).toEqual(["r offline"]));
    fail = false;
    await act(async () => {
      await vi.advanceTimersByTimeAsync(5000);
    });
    await screen.findByText("#1 b1");
    expect(prErrors()).toEqual([]);
    expect(screen.queryByRole("button", { name: "Pull request errors" })).toBeNull();
  } finally {
    vi.useRealTimers();
  }
});
