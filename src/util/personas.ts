// A kind of agent Harness starts (see personas.rs). tools: comma-separated, empty for all. role: empty for an agent type
// queue workers and conversations run as; otherwise the Harness agent it is (triager, context-mapper, judge, assistant).
export type Persona = { name: string; description: string; model: string; tools: string; body: string; role: string };

// The personas a queue item or a conversation can run as: all but Harness's own agents.
export const workPersonas = (all: Persona[]) => all.filter((p) => !p.role);

export const MODELS = ["fable", "opus", "sonnet", "haiku"];
