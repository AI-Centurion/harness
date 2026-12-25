// A promise the test settles by hand, for what shows while a command is still running.
export function later<T = unknown>() {
  let resolve!: (v: T) => void;
  let reject!: (e: unknown) => void;
  const promise = new Promise<T>((res, rej) => ((resolve = res), (reject = rej)));
  return { promise, resolve, reject };
}

// A command handler that throws `message`, so the command rejects.
export const fail = (message: string) => () => {
  throw message;
};
