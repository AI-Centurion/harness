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

// What one room lets its phones send, all of them together, and each GitHub runner on its own: frames and bytes a
// second. A runner keeps under it and a phone (relay/loader/pace.js).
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
