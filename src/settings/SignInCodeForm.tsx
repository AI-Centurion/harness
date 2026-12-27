import { type FormEvent, useState } from "react";

// The code the sign-in page shows when `claude setup-token` cannot hear back from the browser by itself.
export function SignInCodeForm({ sendCode }: { sendCode: (code: string) => Promise<unknown> }) {
  const [code, setCode] = useState("");
  const [error, setError] = useState<string | null>(null);

  function send(event: FormEvent) {
    event.preventDefault();
    setError(null);
    sendCode(code).then(
      () => setCode(""),
      (e) => setError(String(e)),
    );
  }

  return (
    <>
      <form className="settings-row accounts-form" onSubmit={send}>
        <input value={code} onChange={(e) => setCode(e.target.value)} aria-label="Sign-in code" placeholder="If the page shows a code, paste it here" autoComplete="off" spellCheck={false} />
        <button className="close" type="submit">
          Send code
        </button>
      </form>
      {error && <p className="error">{error}</p>}
    </>
  );
}
