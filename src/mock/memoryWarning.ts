// What `health` answers in busy-queue: the queue holds new workers back because memory is short (memory_warning.rs).
const GB = 1024 ** 3;

export const MEMORY_WARNING = {
  title: "The Mac is short of memory",
  description:
    "New workers on this Mac wait until more memory is free. Running workers, conversations and workers on GitHub carry on. To free memory, quit an app you do not need. macOS did not let Harness read the memory of 212 processes, so they are not counted below.",
  resets_at: null,
  memory_users: [
    { name: "Brave Browser", bytes: 3.4 * GB },
    { name: "Harness workers", bytes: 1.8 * GB },
    { name: "Slack", bytes: 1.3 * GB },
    { name: "Harness conversations", bytes: 0.9 * GB },
    { name: "com.apple.WebKit.WebContent", bytes: 0.4 * GB },
    { name: "Harness", bytes: 0.2 * GB },
  ],
};
