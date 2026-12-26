// This page's tunnel to the Mac, opened again whenever it closes until the Mac refuses it.
import { Link, Refused } from "../loader/link.js";
import { goDirect } from "../loader/rtc.js";

const FIRST_RETRY = 500;
const LONGEST_RETRY = 10_000;
// How long the Mac may take to answer once this page shows again, before the tunnel counts as lost.
const ANSWER_WITHIN = 4_000;

const pause = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

export class MacConnection {
  constructor({ address, record, onChange, onRefused }) {
    Object.assign(this, { address, record, onChange, onRefused });
  }

  // Opens the tunnel with a ticket from Harness, or with none when this browser brought one before. Resolves to the Mac's
  // answer: the server's name, host and first path.
  async open(ticket) {
    const { link, answer } = await Link.open(new WebSocket(this.address), this.record.device, this.record.mac, { server: ticket });
    goDirect(link);
    link.onclose = () => (this.link = this.reopen());
    this.link = Promise.resolve(link);
    this.onChange(true);
    return answer;
  }

  async reopen() {
    this.onChange(false);
    for (let wait = FIRST_RETRY; ; wait = Math.min(wait * 2, LONGEST_RETRY)) {
      try {
        await this.open("");
        return this.link;
      } catch (e) {
        if (e instanceof Refused) return this.refused(e);
        await pause(wait);
      }
    }
  }

  refused(e) {
    this.onRefused(e.message);
    // Requests still waiting go nowhere; the page is gone.
    return new Promise(() => {});
  }

  // A stream once there is a tunnel, as Link's `stream`.
  async stream(header, onMessage, onEnd) {
    return (await this.link).stream(header, undefined, onMessage, onEnd);
  }

  // Closes a tunnel that died while the phone slept, so a new one opens at once.
  async check() {
    const link = await this.link;
    const answered = await Promise.race([link.request({ op: "ping" }).catch(() => null), pause(ANSWER_WITHIN)]);
    if (!answered) link.end();
  }
}
