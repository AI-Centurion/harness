// A token bucket: `rate` tokens a second, holding at most `burst`. Kept in the Durable Object's memory, so it starts
// full again when the room wakes from hibernation; that only ever lets a little more through.
export class Bucket {
  private tokens: number;
  private at: number;

  constructor(
    private rate: number,
    private burst: number,
    now: number,
  ) {
    this.tokens = burst;
    this.at = now;
  }

  // Takes `n` tokens if there are that many; false when there are not, and none are taken.
  take(n: number, now: number): boolean {
    this.tokens = Math.min(this.burst, this.tokens + ((now - this.at) / 1000) * this.rate);
    this.at = now;
    if (this.tokens < n) return false;
    this.tokens -= n;
    return true;
  }
}

// What one room lets its devices send, all devices together: frames and bytes a second.
export const FRAMES_PER_SECOND = 500;
export const FRAME_BURST = 1000;
export const BYTES_PER_SECOND = 8 * 1024 * 1024;
export const BYTE_BURST = 16 * 1024 * 1024;

export class RoomLimits {
  private frames: Bucket;
  private bytes: Bucket;

  constructor(now: number) {
    this.frames = new Bucket(FRAMES_PER_SECOND, FRAME_BURST, now);
    this.bytes = new Bucket(BYTES_PER_SECOND, BYTE_BURST, now);
  }

  allow(size: number, now: number): boolean {
    return this.frames.take(1, now) && this.bytes.take(size, now);
  }
}

// What one phone may have relayed in a UTC day, both ways together; the count starts again at midnight UTC.
export const DAILY_BYTES = 1024 * 1024 * 1024;
const DAY_MS = 24 * 60 * 60 * 1000;
const utcDay = (now: number) => new Date(now).toISOString().slice(0, 10);
export const nextMidnight = (now: number) => (Math.floor(now / DAY_MS) + 1) * DAY_MS;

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

  // Today's count for each phone that used the relay today. Earlier days' counts are deleted on the way.
  async today(now: number): Promise<{ device: string; bytes: number }[]> {
    const all = await this.store.list({ prefix: PREFIX });
    const today = `${PREFIX}${utcDay(now)}:`;
    const old = [...all.keys()].filter((k) => !k.startsWith(today));
    if (old.length) await this.store.delete(old);
    return [...all].filter(([k]) => k.startsWith(today)).map(([k, bytes]) => ({ device: k.slice(today.length), bytes }));
  }
}
