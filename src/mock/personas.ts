import { type Persona } from "../util";

// The personas in Settings: one Harness uses for its work, and one the user added.
export const PERSONAS: Persona[] = [
  { name: "worker", description: "Does a queue item and opens its pull request.", model: "opus", tools: "", body: "Do the work described in the brief.", role: "worker" },
  { name: "reviewer", description: "Reads a pull request and reports what is wrong with it.", model: "sonnet", tools: "Read, Grep, Bash", body: "Review the change.", role: "" },
];
