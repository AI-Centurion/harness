// The Mac's side: answers each runner of one workflow run, then measures the link. Prints no address.
//   node mac.js <owner/repo> <run id> <answers branch> <private key file> <runners>
import { execFileSync } from "node:child_process";
import { createPrivateKey } from "node:crypto";
import { mkdtempSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { peer, sendBytes } from "./link.js";
import { importKey, open, seal } from "./seal.js";

const [repo, run, branch, keyFile, runners] = process.argv.slice(2);
const mine = createPrivateKey(readFileSync(keyFile));
const gh = (...args) => execFileSync("gh", args, { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] });
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const round = (n) => Math.round(n * 10) / 10;

async function offerOf(name) {
  for (let i = 0; i < 100; i++, await wait(2000)) {
    const names = gh("api", `repos/${repo}/actions/runs/${run}/artifacts`, "--jq", ".artifacts[].name").split("\n");
    if (!names.includes(name)) continue;
    const dir = mkdtempSync(join(tmpdir(), "offer-"));
    gh("run", "download", run, "-R", repo, "-n", name, "-D", dir);
    return JSON.parse(readFileSync(join(dir, "offer.txt"), "utf8"));
  }
  throw new Error(`no offer ${name}`);
}

async function measure(dc) {
  let next = 1;
  const waiting = new Map();
  dc.onMessage((m) => {
    if (typeof m === "string") return waiting.get(JSON.parse(m).id)?.done();
    const w = waiting.get(Buffer.from(m).readUInt32LE());
    if (w && (w.left -= m.length - 4) <= 0) w.done();
  });
  const ask = (op, size = 0) =>
    new Promise((resolve) => {
      const id = next++;
      waiting.set(id, { left: size, done: () => (waiting.delete(id), resolve()) });
      dc.sendMessage(JSON.stringify({ op, id, size }));
    });
  const timed = async (work) => {
    const start = performance.now();
    await work();
    return performance.now() - start;
  };
  const pings = [];
  for (let i = 0; i < 40; i++) pings.push(await timed(() => ask("ping")));
  pings.sort((a, b) => a - b);
  // A development server's page: 600 modules of 15 KB, at most 100 asked for at once.
  const page = await timed(async () => {
    let left = 600;
    await Promise.all(Array.from({ length: 100 }, async () => { while (left-- > 0) await ask("get", 15 * 1024); }));
  });
  const MB = 1024 * 1024;
  const down = await timed(() => ask("get", 20 * MB));
  // The channel keeps order: the reply to a ping sent last says all before it arrived.
  const up = await timed(async () => { await sendBytes(dc, 0, 10 * MB); await ask("ping"); });
  return { pingMs: round(pings[20]), slowPingMs: round(pings[37]), page600FilesMs: Math.round(page), fromRunnerMBs: round(20 / (down / 1000)), toRunnerMBs: round(10 / (up / 1000)) };
}

async function one(n) {
  const name = `offer-${n}`;
  const { key, offer } = await offerOf(name);
  const runner = importKey(key);
  const { sdp, type } = JSON.parse(open(mine, runner, "offer", offer));
  const { pc, ended, description } = peer(name);
  const channel = new Promise((resolve) => pc.onDataChannel((dc) => (dc.isOpen() ? resolve(dc) : dc.onOpen(() => resolve(dc)))));
  pc.setRemoteDescription(sdp, type);
  const answer = seal(mine, runner, "answer", await description());
  gh("api", "-X", "PUT", `repos/${repo}/contents/${run}-${n}`, "-f", `branch=${branch}`, "-f", `message=test: answer ${n}`, "-f", `content=${Buffer.from(answer).toString("base64")}`, "--silent");
  const dc = await Promise.race([channel, ended.then(() => null), wait(60000).then(() => null)]);
  if (!dc) return { runner: n, direct: false };
  const pair = pc.getSelectedCandidatePair();
  const link = { runner: n, direct: true, macCandidate: pair?.local.type, runnerCandidate: pair?.remote.type, ipv6: pair?.remote.address?.includes(":") };
  const numbers = await Promise.race([measure(dc), wait(120000).then(() => ({ measuring: "timed out" }))]);
  pc.close();
  return { ...link, ...numbers };
}

for (let n = 1; n <= Number(runners); n++) {
  try {
    console.log(JSON.stringify(await one(n)));
  } catch (e) {
    console.log(JSON.stringify({ runner: n, error: String(e.message).slice(0, 300) }));
  }
}
process.exit(0);
