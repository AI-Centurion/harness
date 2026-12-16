import { type Tokens } from "./types";

export const hasTokens = (tokens: Tokens | string | null): tokens is Tokens => Array.isArray(tokens) && tokens.some((t) => t > 0);

export function TokensFact({ tokens }: { tokens: Tokens }) {
  const n = new Intl.NumberFormat("en-US", { notation: "compact", maximumFractionDigits: 1 }).format;
  // Price weights as in `assistant_tokens` in src-tauri/src/usage.rs.
  const estimate = tokens[0] + 5 * tokens[1] + 0.1 * tokens[2] + 1.25 * tokens[3];
  return (
    <span
      className="pr-tokens"
      title={`${n(tokens.reduce((a, b) => a + b, 0))} tokens: ${["input", "output", "cache read", "cache write"].map((l, i) => `${n(tokens[i])} ${l}`).join(" · ")}\n\nTokens used by the Claude sessions that worked on this branch. The estimate weights each kind of token by its price against input: cache reads count a tenth, cache writes 1.25 times and output 5 times.`}
    >
      <span className="muted">Tokens</span> ~{n(estimate)} estimated
    </span>
  );
}
