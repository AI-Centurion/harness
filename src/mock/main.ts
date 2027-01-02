// The entry of /mock.html: the app on a mocked back end, for looking at the UI in a browser. mockIPC must be in place
// before the app loads: src/transport.ts reads window.__TAURI_INTERNALS__ once, when it is first evaluated, and picks
// the desktop app's transport (not the phone's) only when it is there.
import { mockIPC } from "@tauri-apps/api/mocks";
import { attachmentStateFrom, showAttachmentState } from "./attachmentStates";
import { mockBackEnd } from "./ipc";
import { scenarioFrom } from "./scenarios";

const scenario = scenarioFrom(location.search);
mockIPC(mockBackEnd(scenario), { shouldMockEvents: true });
// The Mac app sets this on a Mac that can dictate (src-tauri/src/dictation.rs); here it shows the microphone buttons.
window.__HARNESS_DICTATION__ = true;
// `?startup` plays the start-up animation, as a start by the user does in the Mac app.
window.__HARNESS_STARTED_BY_USER__ = new URLSearchParams(location.search).has("startup");
// The scenario's project opens selected, as one picked in an earlier run would.
localStorage.setItem("selection", JSON.stringify({ project: scenario.selected, view: scenario.selected && { session: "project" } }));
await import("../main");
const attachmentState = attachmentStateFrom(location.search);
if (attachmentState) void showAttachmentState(attachmentState);
