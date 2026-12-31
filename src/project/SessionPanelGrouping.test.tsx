import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { backend, id, folder, pr, panel, prList, heading, prErrors, worker } from "./SessionPanel.helpers";

test("the grouping is chosen on the heading, saved per project, and read back", async () => {
  const [a, b] = [folder("alpha"), folder("beta")];
  backend({
    pull_requests: ({ cwd }) =>
      cwd === a
        ? [pr(1, { headRefName: "shared", files: ["x.ts"] }), pr(2, { files: ["x.ts"] })]
        : [pr(3, { headRefName: "shared", files: ["x.ts"] }), pr(4, { files: ["y.ts"] })],
  });
  const first = panel({ cwds: [a, b] });
  await screen.findByText("b2");
  await screen.findByText("b4");
  const select = () => screen.getByRole("combobox", { name: "Group pull requests by" }) as HTMLSelectElement;
  const choose = (value: string) => fireEvent.change(select(), { target: { value } });
  expect(Array.from(select().options).map((o) => o.textContent)).toEqual(["Conflicts", "Repo", "Branch name", "Next step", "None"]);
  expect(select().value).toBe("files");
  // The same path in two repos is not shared.
  expect(prList()).toEqual(["[Change the same file]", "(Both change x.ts)", "shared in alpha", "b2 in alpha", "[No overlap]", "shared in beta", "b4 in beta"]);
  choose("repo");
  expect(select().value).toBe("repo");
  expect(prList()).toEqual(["[alpha]", "shared", "b2", "[beta]", "shared", "b4"]);
  expect(localStorage.getItem(`${id}/prGrouping`)).toBe("repo");
  choose("branch");
  expect(prList()).toEqual(["[shared]", "alpha", "beta", "[In one repository only]", "b2 in alpha", "b4 in beta"]);
  // Choosing from the dropdown does not fold the group.
  expect(heading("Pull requests")).toBeTruthy();
  first.unmount();
  panel({ cwds: [a, b] });
  await screen.findByText("alpha", { selector: ".pr-name .sr-only" });
  expect(select().value).toBe("branch");
});

test("Next step puts a ready pull request an agent is working on under Wait, and None drops every heading", async () => {
  localStorage.setItem(`${id}/prGrouping`, "next");
  backend({
    pull_requests: () => [
      pr(1, { checks: { state: "failed", failing: ["ci"] } }),
      pr(2, { readyToMerge: true }),
      pr(3, { readyToMerge: true }),
      pr(4, { baseRefName: "b2", mergeable: "CONFLICTING" }),
    ],
  });
  panel({ workers: [worker(1, { branch: "b3", agent_working: true })] });
  await screen.findByText("b2");
  expect(prList()).toEqual(["[Merge]", "b2", "b4", "[Fix]", "b1", "[Wait]", "b3"]);
  fireEvent.change(screen.getByRole("combobox", { name: "Group pull requests by" }), { target: { value: "none" } });
  expect(prList()).toEqual(["b1", "b2", "b4", "b3"]);
  expect(localStorage.getItem(`${id}/prGrouping`)).toBe("none");
});

test.each(["mergeable", "bogus"])("a saved grouping of %s opens in Conflicts", async (saved) => {
  localStorage.setItem(`${id}/prGrouping`, saved);
  backend({ pull_requests: () => [pr(1)] });
  panel();
  await screen.findByText("b1");
  expect((screen.getByRole("combobox", { name: "Group pull requests by" }) as HTMLSelectElement).value).toBe("files");
  expect(localStorage.getItem(`${id}/prGrouping`)).toBe("files");
});

test("a pull request hidden by only mine makes no file shared", async () => {
  backend({
    pull_requests: () => [pr(1, { files: ["x.ts"] }), pr(2, { involved: false, files: ["x.ts"] }), pr(3, { files: ["y.ts"] })],
  });
  panel();
  await screen.findByText("b1");
  expect(prList()).toEqual(["[No overlap]", "b1", "b3"]);
  fireEvent.click(screen.getByText("Show all"));
  expect(prList()).toEqual(["[Change the same file]", "(Both change x.ts)", "b1", "b2", "[No overlap]", "b3"]);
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
    await screen.findByText("b1");
    expect(prErrors()).toEqual([]);
    expect(screen.queryByRole("button", { name: "Pull request errors" })).toBeNull();
  } finally {
    vi.useRealTimers();
  }
});
