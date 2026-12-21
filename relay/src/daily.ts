// What one phone may have relayed in a UTC day, both ways together; the count starts again at midnight UTC.
export const DAILY_BYTES = 1024 * 1024 * 1024;
const DAY_MS = 24 * 60 * 60 * 1000;
const utcDay = (now: number) => new Date(now).toISOString().slice(0, 10);
const nextMidnight = (now: number) => (Math.floor(now / DAY_MS) + 1) * DAY_MS;

// One phone's bytes today; `resetsAt` is the next midnight UTC, in seconds.
export type DeviceUsage = { device: string; bytes: number; quota: number; resetsAt: number };
export type Usage = { quota: number; resetsAt: number; devices: DeviceUsage[] };

// The Durable Object's storage, or a Map in the tests: it outlives hibernation, so the counts do too.
export interface Store {
  get(key: string): Promise<number | undefined>;
  put(key: string, value: number): Promise<void>;
  list(options: { prefix: string }): Promise<Map<string, number>>;
  delete(keys: string[]): Promise<unknown>;
}

const PREFIX = "bytes:";

// Each phone's relayed bytes today, kept under `bytes:<UTC date>:<phone key>`.
export class DailyBytes {
  constructor(private store: Store) {}

  private key = (phone: string, now: number) => `${PREFIX}${utcDay(now)}:${phone}`;

  async over(phone: string, now: number): Promise<boolean> {
    return ((await this.store.get(this.key(phone, now))) ?? 0) >= DAILY_BYTES;
  }

  // Counts `n` bytes for the phone; false, counting nothing, when they would take it over DAILY_BYTES.
  async add(phone: string, n: number, now: number): Promise<boolean> {
    const key = this.key(phone, now);
    const used = (await this.store.get(key)) ?? 0;
    if (used + n > DAILY_BYTES) return false;
    await this.store.put(key, used + n);
    return true;
  }

  // What the Mac's usage panel shows: the quota, when it resets, and each phone that used the relay today.
  async report(now: number): Promise<Usage> {
    const resetsAt = Math.floor(nextMidnight(now) / 1000);
    const devices = (await this.today(now)).map((d) => ({ ...d, quota: DAILY_BYTES, resetsAt }));
    return { quota: DAILY_BYTES, resetsAt, devices };
  }

  // Today's count for each phone that used the relay today. Earlier days' counts are deleted on the way.
  private async today(now: number): Promise<{ device: string; bytes: number }[]> {
    const all = await this.store.list({ prefix: PREFIX });
    const today = `${PREFIX}${utcDay(now)}:`;
    const old = [...all.keys()].filter((k) => !k.startsWith(today));
    if (old.length) await this.store.delete(old);
    return [...all].filter(([k]) => k.startsWith(today)).map(([k, bytes]) => ({ device: k.slice(today.length), bytes }));
  }
}
