// The runner's side: `offer.txt` is uploaded as an artifact, and the answer is read from the answers branch.
import { generateKeyPairSync } from "node:crypto";
import { readFileSync, renameSync, writeFileSync } from "node:fs";
import { peer, sendBytes } from "./link.js";
import { exportKey, importKey, open, seal } from "./seal.js";

const { ANSWERS_BRANCH, ANSWER_NAME, GH_TOKEN, GITHUB_REPOSITORY } = process.env;
const mac = importKey(readFileSync(new URL("mac-key.txt", import.meta.url), "utf8").trim());
const { privateKey, publicKey } = generateKeyPairSync("x25519");

const { pc, ended, description } = peer("runner");
const dc = pc.createDataChannel("test");
dc.onOpen(() => console.log("channel open"));
dc.onMessage((message) => {
  if (typeof message !== "string") return; // The upload test: the ping after it confirms its arrival.
  const { op, id, size } = JSON.parse(message);
  if (op === "ping") dc.sendMessage(JSON.stringify({ id }));
  if (op === "get") void sendBytes(dc, id, size);
});

const offer = await description();
writeFileSync("offer.part", JSON.stringify({ key: exportKey(publicKey), offer: seal(privateKey, mac, "offer", offer) }));
renameSync("offer.part", "offer.txt");
console.log("offer written");

const url = `https://api.github.com/repos/${GITHUB_REPOSITORY}/contents/${ANSWER_NAME}?ref=${ANSWERS_BRANCH}`;
const headers = { authorization: `Bearer ${GH_TOKEN}`, accept: "application/vnd.github.raw+json" };
let answer;
for (let i = 0; i < 240 && !answer; i++) {
  const res = await fetch(url, { headers });
  if (res.ok) answer = await res.text();
  else await new Promise((r) => setTimeout(r, 2000));
}
if (!answer) throw new Error("no answer from the Mac");
const { sdp, type } = JSON.parse(open(privateKey, mac, "answer", answer.trim()));
pc.setRemoteDescription(sdp, type);
console.log(`ended: ${await Promise.race([ended, new Promise((r) => setTimeout(() => r("time up"), 180000))])}`);
process.exit(0);
