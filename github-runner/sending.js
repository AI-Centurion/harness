// Messages waiting to be sent, taken from each stream in turn, so a large file does not hold up the others.
export class FairQueue {
  waiting = new Map();

  add(stream, message) {
    if (!this.waiting.has(stream)) this.waiting.set(stream, []);
    this.waiting.get(stream).push(message);
  }

  take() {
    const [first] = this.waiting;
    if (!first) return undefined;
    const [stream, messages] = first;
    const message = messages.shift();
    // To the back of the line.
    this.waiting.delete(stream);
    if (messages.length) this.waiting.set(stream, messages);
    return { stream, ...message };
  }

  drop(stream) {
    this.waiting.delete(stream);
  }
}
