// A tunnel's frames go over the relay, or straight to the Mac while there is a direct link (rtc.js), and either side may
// change path at any time. The number each sealed frame starts with (relay/loader/noise.js) puts them back in order.
// The relay loses no frame while its socket is open; a direct link that drops may, so the frames sent on it are kept
// until the other side confirms them. The Mac's side is src-tauri/src/remote/runner/two_paths.rs.

const numberOf = (frame) => Number(new DataView(frame.buffer, frame.byteOffset).getBigUint64(0));
// More frames than this waiting for an earlier one means that one is not coming.
const MOST_EARLY = 20_000;

export class Arriving {
  next = 0;
  early = new Map();

  // The frames that can be read now that `frame` came, in order: none while an earlier one is missing, or when it came before.
  take(frame) {
    const number = numberOf(frame);
    if (number < this.next || this.early.has(number)) return [];
    this.early.set(number, frame);
    if (this.early.size > MOST_EARLY) throw new Error("A frame from the Mac is missing.");
    const ready = [];
    for (let found; (found = this.early.get(this.next)); this.next++) {
      this.early.delete(this.next);
      ready.push(found);
    }
    return ready;
  }
}

export class Unconfirmed {
  frames = [];

  add(frame) {
    this.frames.push(frame);
  }

  // The other side has every frame before number `upTo`.
  confirmed(upTo) {
    let held = 0;
    while (held < this.frames.length && numberOf(this.frames[held]) < upTo) held++;
    this.frames.splice(0, held);
  }

  // Every frame that may be lost, to be sent again.
  takeAll() {
    return this.frames.splice(0);
  }
}
