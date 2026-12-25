import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import App from "../App";
import { lastStream, PAGE, peopleMessage, PRIYA, streams, viewMessage, WILL } from "../follow/follow.helpers";
import { OWNER_ME } from "../mock/shared";
import { chatsFor, item, select, serve, stored, THREE } from "./App.helpers";

vi.mock("../transport/followStream", () => import("../follow/follow.helpers"));

const receive = (...messages: Parameters<ReturnType<typeof lastStream>["receive"]>[0][]) => act(async () => messages.forEach((m) => lastStream().receive(m)));

beforeEach(async () => {
  streams.length = 0;
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.show = function () {
    this.open = true;
  };
  select("p1");
  localStorage.setItem("chatTab", "1");
  serve({ projects: THREE, listed: true, queue: [item(1, "p1"), item(2, "p2")], me: OWNER_ME, shared: chatsFor(OWNER_ME) });
  render(<App />);
  await waitFor(() => expect(streams.length).toBeGreaterThan(0));
});

const following = peopleMessage(PRIYA, [WILL]);

test("Follow me sends the page this window shows", async () => {
  fireEvent.click(await screen.findByRole("button", { name: "Follow me" }));
  expect(lastStream().sent[0]).toMatchObject({ op: "present", view: { page: { project: "p1", brief: null } } });
});

test("a follower's window opens the presenter's project and stays there after, without saving it", async () => {
  const shown = () => document.querySelector("main .main-bar")?.textContent;
  await receive(following, viewMessage({ ...PAGE, project: "p2", brief: 2, showBrief: true }));
  await waitFor(() => expect(shown()).toContain("Beta"));
  expect(screen.getByText(/You are following Priya/, { selector: ".chat .follow-status" })).toBeTruthy();
  await receive(peopleMessage(null));
  expect(shown()).toContain("Beta");
  expect(stored()).toMatchObject({ project: "p1" });
});

test("the presenter's dialogs open here and close when following ends", async () => {
  await receive(following, viewMessage({ ...PAGE, dialog: { kind: "settings" } }));
  await waitFor(() => expect(document.querySelector("dialog[data-followed].settings-window")).toBeTruthy());
  await receive(peopleMessage(null));
  await waitFor(() => expect(document.querySelector(".settings-window")).toBeNull());
});

test("says so while the presenter is on something this person can't see", async () => {
  await receive(following, { hidden: true });
  expect(await screen.findByText("Priya is on something you can't see.")).toBeTruthy();
  await receive(viewMessage(PAGE));
  await waitFor(() => expect(screen.queryByText("Priya is on something you can't see.")).toBeNull());
});
