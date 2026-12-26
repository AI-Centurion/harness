// Under what the relay lets a runner, or a room's phones, send (relay/src/limits.ts), as it closes the connection of one
// that sends more.
const FRAMES_PER_SECOND = 400;
const BYTES_PER_SECOND = 6 * 1024 * 1024;
const SECONDS_AT_ONCE = 1.5;

// How long to wait before each frame sent through the relay, so it never closes the connection for sending too much.
export class RelayPace {
  constructor(now = () => performance.now()) {
    this.now = now;
    this.free = now();
  }

  // Milliseconds to wait before sending `bytes`, which it counts as sent.
  wait(bytes) {
    const cost = Math.max(1000 / FRAMES_PER_SECOND, (bytes / BYTES_PER_SECOND) * 1000);
    this.free = Math.max(this.free, this.now()) + cost;
    return Math.max(0, this.free - this.now() - SECONDS_AT_ONCE * 1000);
  }
}
