import { useState } from "react";
import { invoke, isRemote } from "../transport";
import { type Email, type Message, personName } from "./types";

// One email of a thread. `folded`: only its sender and how it starts, until clicked; a click on its heading folds it
// again. `time` is when it was sent, as shown.
export function EmailMessage({ message: m, email, time, folded, onFold }: { message: Message; email: Email; time: string; folded: boolean; onFold: () => void }) {
  const sender = m.from_me ? "You" : m.sender;
  return (
    <article className="email" data-from-me={m.from_me || undefined}>
      <button className="email-heading" aria-expanded={!folded} onClick={onFold}>
        <strong>{sender}</strong>{" "}
        {folded && <span>{m.text || email.attachments[0]?.file_name}</span>}{" "}
        <small>{time}</small>
      </button>
      {!folded && <EmailBody message={m} email={email} />}
    </article>
  );
}

function EmailBody({ message: m, email }: { message: Message; email: Email }) {
  const [quoteShown, setQuoteShown] = useState(false);
  return (
    <>
      <p className="email-recipients">to {email.recipients.map((p) => (p.me ? "you" : personName(p))).join(", ") || "nobody named"}</p>
      <p className="inbox-text">{m.text}</p>
      {email.quoted && (
        <button className="email-quote-button" title={quoteShown ? "Hide the earlier emails" : "Show the earlier emails quoted here"} aria-label="Earlier emails" aria-expanded={quoteShown} onClick={() => setQuoteShown(!quoteShown)}>
          …
        </button>
      )}
      {quoteShown && <p className="inbox-text email-quote">{email.quoted}</p>}
      {email.attachments.length > 0 && <AttachedFiles message={m.id} files={email.attachments} />}
    </>
  );
}

// An email's files; on the Mac, a click saves one in Downloads and shows it in Finder.
function AttachedFiles({ message, files }: { message: number; files: Email["attachments"] }) {
  const [saving, setSaving] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const save = (part: string) => {
    setSaving(part);
    setError(null);
    invoke("save_email_attachment", { message, part })
      .catch((e) => setError(String(e)))
      .finally(() => setSaving(null));
  };
  return (
    <div className="email-files">
      {files.map((f) => (
        <button key={f.part} disabled={isRemote || saving !== null} title={isRemote ? "Save it from Harness on your Mac" : "Save in Downloads"} onClick={() => save(f.part)}>
          📄 {f.file_name} · {saving === f.part ? "Saving…" : fileSize(f.size)}
        </button>
      ))}
      {error && <p className="error">{error}</p>}
    </div>
  );
}

export function fileSize(bytes: number) {
  return bytes < 1_000_000 ? `${Math.max(1, Math.round(bytes / 1000))} KB` : `${(bytes / 1_000_000).toFixed(1)} MB`;
}
