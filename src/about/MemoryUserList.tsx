// An app or a group of Harness's agents, and the memory its processes use together (memory_use.rs).
export type MemoryUser = { name: string; bytes: number };

const MB = 1024 ** 2;
const GB = 1024 ** 3;

// In units of 1024, as Activity Monitor's Memory column.
function formatMemory(bytes: number) {
  return bytes >= GB ? `${(bytes / GB).toFixed(1)} GB` : `${Math.round(bytes / MB)} MB`;
}

export function MemoryUserList({ users }: { users: MemoryUser[] }) {
  return (
    <ul className="memory-users" aria-label="Largest users of memory">
      {users.map((u) => (
        <li key={u.name}>
          <span>{u.name}</span>
          <span>{formatMemory(u.bytes)}</span>
        </li>
      ))}
    </ul>
  );
}
