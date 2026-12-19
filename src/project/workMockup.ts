// The WORK group mockup (WorkGroup.tsx) replaces Pull requests, Agents and Working trees only on the mocked back end
// opened with `?work`, as in /mock.html?scenario=busy-queue&work. The app and its tests keep the three groups.
export const workMockup = location.pathname.endsWith("/mock.html") && new URLSearchParams(location.search).has("work");
