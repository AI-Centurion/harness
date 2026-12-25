// Markdown's diagrams and images: ```mermaid blocks, images linked from a pull request, and images in the repository.
import { act, fireEvent, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { expect, test, vi } from "vitest";
import { AttachmentImage, CopyBox, LoadedImage, Markdown, RepoImage, repoImagePath, splitImages } from "./markdown";

const mermaid = vi.hoisted(() => ({ initialize: vi.fn(), render: vi.fn(async () => ({ svg: "<svg><text>drawn</text></svg>" })) }));
vi.mock("mermaid", () => ({ default: mermaid }));

// Images are cached by repository and link for the whole run, so each test uses its own repository folder.
let repos = 0;
const repo = () => `/src/repo-${++repos}`;
function answer(over: Record<string, (args: Record<string, string>) => unknown>) {
  vi.mocked(invoke).mockImplementation((async (cmd: string, args?: Record<string, string>) => over[cmd]?.(args!)) as typeof invoke);
}
// A load the test finishes when it chooses.
type Late = { promise: Promise<string>; resolve: (url: string) => void; reject: (why: string) => void };
function later(): Late {
  const late = {} as Late;
  late.promise = new Promise((resolve, reject) => Object.assign(late, { resolve, reject }));
  return late;
}
const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);

test.each([
  ["docs/guide.md", "shot.png", "docs/shot.png"],
  ["docs/guide.md", "./img/shot.png", "docs/img/shot.png"],
  ["docs/guide.md", "../img//shot.png", "img/shot.png"],
  ["docs/guide.md", "/img/shot.png", "img/shot.png"],
  ["guide.md", "shot%20one.png?raw=1#top", "shot one.png"],
  ["guide.md", "../shot.png", null],
  ["docs/guide.md", "..", null],
  ["guide.md", "https://example.com/a.png", null],
  ["guide.md", "data:image/png;base64,AAAA", null],
  ["guide.md", "//example.com/a.png", null],
  ["guide.md", "%E0%A4%A.png", null],
  ["guide.md", "#top", null],
])("in %s, the link %s is the repository's %s", (file, src, path) => {
  expect(repoImagePath(file, src)).toBe(path);
});

// jsdom has no ResizeObserver, which a code block's copy buttons use.
vi.stubGlobal("ResizeObserver", class { observe() {} disconnect() {} });

test("a ```mermaid block is drawn as its diagram, and another language stays code", async () => {
  const { container } = render(<Markdown text={"```mermaid\ngraph TD; A-->B\n```\n\n```js\nlet a = 1;\n```"} />);
  expect((await screen.findByRole("img", { name: "Diagram" })).textContent).toBe("drawn");
  expect(mermaid.render).toHaveBeenCalledWith(expect.any(String), "graph TD; A-->B");
  expect(container.querySelector("pre code")!.textContent).toBe("let a = 1;\n");
  expect(container.querySelectorAll(".copy-box")).toHaveLength(2);
});

test("without a repository an image shows as its alt text and nothing is fetched", () => {
  render(<Markdown text="![A shot](shot.png)" />);
  expect(screen.getByText("A shot")).toBeTruthy();
  expect(invoke).not.toHaveBeenCalled();
});

test("a file's relative image comes from the repository at its commit; a web link and a plain text's links go through the pull request", async () => {
  const cwd = repo();
  answer({ pull_request_file_image: ({ path }) => `data:image/png;base64,${path}`, pull_request_image: ({ url }) => `data:image/png;base64,${url}` });
  render(<Markdown cwd={cwd} file={{ reference: "abc", path: "docs/guide.md" }} text="![Local](img/a.png) ![Web](https://example.com/b.png)" />);
  expect(((await screen.findByAltText("Local")) as HTMLImageElement).src).toBe("data:image/png;base64,docs/img/a.png");
  expect(((await screen.findByAltText("Web")) as HTMLImageElement).src).toBe("data:image/png;base64,https://example.com/b.png");
  expect(calls("pull_request_file_image")).toEqual([{ cwd, reference: "abc", path: "docs/img/a.png" }]);
  render(<Markdown cwd={cwd} text="![Plain](img/c.png)" />);
  expect(((await screen.findByAltText("Plain")) as HTMLImageElement).src).toBe("data:image/png;base64,img/c.png");
  expect(calls("pull_request_image")).toEqual([{ cwd, url: "https://example.com/b.png" }, { cwd, url: "img/c.png" }]);
});

test("a pull request image that cannot be fetched says why, and links to a web address", async () => {
  const cwd = repo();
  answer({ pull_request_image: () => Promise.reject("HTTP 404") });
  const { container } = render(<Markdown cwd={cwd} html text={'![Web](https://example.com/b.png) ![](https://example.com/c.png) ![Local](c.png) <img alt="None">'} />);
  expect(await screen.findAllByText("(image not shown: HTTP 404)")).toHaveLength(3);
  const links = [...container.querySelectorAll("a")];
  expect(links.map((a) => a.textContent)).toEqual(["Web", "https://example.com/c.png"]);
  fireEvent.click(links[0]);
  expect(invoke).toHaveBeenCalledWith("open_url", { url: "https://example.com/b.png" });
  expect(container.textContent).toContain("Local (image not shown: HTTP 404)");
  expect(container.textContent).toContain("None");
  expect(calls("pull_request_image")).toHaveLength(3);
});

test("an image whose link is taken away after it failed shows its alt text and the failure, with no link", async () => {
  const cwd = repo();
  answer({ pull_request_image: () => Promise.reject("HTTP 404") });
  const { container, rerender } = render(<Markdown cwd={cwd} html text={'<img alt="Gone" src="https://example.com/d.png">'} />);
  expect(await screen.findByText("(image not shown: HTTP 404)")).toBeTruthy();
  expect(container.querySelector("a")?.textContent).toBe("Gone");
  rerender(<Markdown cwd={cwd} html text={'<img alt="Gone">'} />);
  expect(container.querySelector("a")).toBeNull();
  expect(container.textContent).toBe("Gone (image not shown: HTTP 404)");
});

test("an image fetched once shows at once the next time, and a failed one is fetched again", async () => {
  const cwd = repo();
  let tries = 0;
  answer({ pull_request_file_image: () => (++tries === 1 ? Promise.reject("busy") : "data:image/png;base64,BBBB") });
  const first = render(<RepoImage cwd={cwd} reference="abc" path="a.png" alt="A" />);
  expect(await screen.findByText("(image not shown: busy)")).toBeTruthy();
  first.unmount();
  const second = render(<RepoImage cwd={cwd} reference="abc" path="a.png" alt="A" />);
  expect(second.container.textContent).toBe("A");
  expect(((await screen.findByAltText("A")) as HTMLImageElement).src).toBe("data:image/png;base64,BBBB");
  second.unmount();
  render(<RepoImage cwd={cwd} reference="abc" path="a.png" alt="A" />);
  expect((screen.getByAltText("A") as HTMLImageElement).src).toBe("data:image/png;base64,BBBB");
  expect(tries).toBe(2);
});

test("an image that has gone away drops a late answer", async () => {
  let settle!: (url: string) => void;
  answer({ pull_request_file_image: () => new Promise((res) => (settle = res)) });
  const errors = vi.spyOn(console, "error");
  const { unmount } = render(<RepoImage cwd={repo()} reference="abc" path="a.png" />);
  unmount();
  await act(async () => settle("data:image/png;base64,CCCC"));
  expect(errors).not.toHaveBeenCalled();
});

test("a <pre> without code, and an empty code block, show as they are with copy buttons", () => {
  const { container } = render(<Markdown html text={"<pre>plain</pre>\n\n```\n```"} />);
  expect([...container.querySelectorAll(".copy-box pre")].map((p) => p.textContent)).toEqual(["plain", ""]);
  expect(mermaid.render).not.toHaveBeenCalled();
});

const RESIZE = ", original 2816x1376, displayed at 2576x1259. Multiply coordinates by 1.09 to map to original image.";
const CLAUDE_PATH = "/private/tmp/claude-501/-Users-will/abc/images/4.png";
const ATTACHMENT_FOLDER = "/Users/will/Library/Application Support/dev.harness.desktop/attachments";
const RUNNER_IMAGES = "/home/runner/work/_temp/harness-run-2e1e1979-6588/images";

test.each([
  ["a Claude Code image", `[Image: source: ${CLAUDE_PATH}]`, CLAUDE_PATH],
  ["a Claude Code image that was resized", `[Image: source: ${CLAUDE_PATH}${RESIZE}]`, CLAUDE_PATH],
  ["an attachment", `[Image: source: ${ATTACHMENT_FOLDER}/59b7-2e.png]`, "59b7-2e.png"],
  ["an attachment that was resized", `[Image: source: ${ATTACHMENT_FOLDER}/59b7-2e.png${RESIZE}]`, "59b7-2e.png"],
  ["an attachment sent to a GitHub run", `- ${RUNNER_IMAGES}/59b7-2e.png`, "59b7-2e.png"],
])("a message with %s shows the image and drops its source line", (_, line, source) => {
  expect(splitImages(`Look at this\n${line}`)).toEqual({ text: "Look at this", images: [source] });
});

test("a sent image given by path is read from Claude Code's folder", async () => {
  answer({ read_claude_image: () => "data:image/png;base64,SENT" });
  render(<AttachmentImage source={CLAUDE_PATH} />);
  expect(((await screen.findByAltText("Sent image")) as HTMLImageElement).src).toBe("data:image/png;base64,SENT");
  expect(calls("read_claude_image")).toEqual([{ path: CLAUDE_PATH }]);
});

test.each([
  ["succeeds", (late: Late) => late.resolve("data:image/png;base64,OLD")],
  ["fails", (late: Late) => late.reject("gone")],
])("an image's earlier load that %s after the image changed does not replace it", async (_, finish) => {
  const late = later();
  const page = render(<LoadedImage cacheKey={`${repo()}/old`} load={() => late.promise} alt="Slack image" />);
  page.rerender(<LoadedImage cacheKey={`${repo()}/new`} load={async () => "data:image/png;base64,NEW"} alt="Slack image" />);
  expect(((await screen.findByAltText("Slack image")) as HTMLImageElement).src).toBe("data:image/png;base64,NEW");
  await act(async () => {
    finish(late);
    await late.promise.catch(() => {});
  });
  expect((screen.getByAltText("Slack image") as HTMLImageElement).src).toBe("data:image/png;base64,NEW");
  expect(screen.queryByText(/Image not shown/)).toBeNull();
});

test("an image that cannot be loaded says why", async () => {
  render(<LoadedImage cacheKey={`${repo()}/broken`} load={() => Promise.reject("Slack refused it")} alt="Slack image" />);
  expect(await screen.findByText("Image not shown: Slack refused it")).toBeTruthy();
});

test("a box with text gets a copy button at its top and bottom, one without text none", () => {
  const page = render(<CopyBox text="hello">hello</CopyBox>);
  expect([...page.container.querySelectorAll(".log-copy")].map((b) => b.className)).toEqual(["log-copy top", "log-copy bottom"]);
  page.rerender(<CopyBox text={null}>a tool line</CopyBox>);
  expect(page.container.querySelectorAll(".log-copy")).toHaveLength(0);
});

test("a box exactly the tall height is tall, one a pixel shorter is not", () => {
  let height = 120;
  const tall = vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockImplementation(() => height);
  vi.stubGlobal("ResizeObserver", class { constructor(private fire: () => void) {} observe() { this.fire(); } disconnect() {} });
  expect(render(<CopyBox text="a">a</CopyBox>).container.querySelector(".copy-box")!.classList.contains("tall")).toBe(true);
  height = 119;
  expect(render(<CopyBox text="b">b</CopyBox>).container.querySelectorAll(".copy-box")[0].classList.contains("tall")).toBe(false);
  tall.mockRestore();
  vi.stubGlobal("ResizeObserver", class { observe() {} disconnect() {} });
});
