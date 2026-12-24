import { useEffect, useState } from "react";
import { invoke, isRemote } from "../transport";
import { HelpTip } from "../HelpTip";
import { SettingsCard, SettingsCardBody } from "./window/SettingsCard";

// The guide to how the user writes (slack/store.rs `Voice`): learned from `messages` of their messages at
// `learned_at` (seconds), both 0 when the user wrote it.
export type SlackVoice = { guide: string; messages: number; learned_at: number };

// The user's voice, in Settings under Slack: Learn my voice reads the user's messages in public channels and has Claude write a
// guide to how they write, which the user can edit. Learning and saving work on the Mac only; the phone shows the guide.
export function SlackVoiceCard() {
  const [voice, setVoice] = useState<SlackVoice | null>(null);
  const [draft, setDraft] = useState("");
  const [learning, setLearning] = useState(false);
  const [error, setError] = useState<string | null>(null);

  function show(v: SlackVoice | null) {
    setVoice(v);
    setDraft(v?.guide ?? "");
  }

  useEffect(() => void invoke<SlackVoice | null>("slack_voice").then(show, (e) => setError(String(e))), []);

  async function run(call: () => Promise<SlackVoice | null>) {
    setError(null);
    try {
      show(await call());
    } catch (e) {
      setError(String(e));
    }
  }

  async function learn() {
    setLearning(true);
    await run(() => invoke<SlackVoice>("learn_slack_voice"));
    setLearning(false);
  }

  const save = () => run(() => invoke<SlackVoice | null>("set_slack_voice", { guide: draft }));

  const edited = draft.trim() !== (voice?.guide ?? "");
  return (
    <SettingsCard
      icon="pen"
      tone="series-3"
      title="Your voice"
      help={
        <HelpTip about="Your voice">
          A guide to how you write, for Claude. Learn my voice reads your last 200 messages in public channels, never direct messages or private
          channels. You can edit the guide.
        </HelpTip>
      }
      end={
        !isRemote &&
        (learning ? (
          <span className="settings-hint">Reading your messages…</span>
        ) : (
          <button className="close" onClick={learn}>
            {voice ? "Learn again" : "Learn my voice"}
          </button>
        ))
      }
    >
      <SettingsCardBody>
        {(voice || !isRemote) && (
          <textarea aria-label="Your voice" readOnly={isRemote || learning} spellCheck={false} value={draft} onChange={(e) => setDraft(e.target.value)} />
        )}
        <p className="settings-note">{learnedFrom(voice)}</p>
        {!isRemote && edited && (
          <div className="settings-buttons">
            <button className="close" data-primary onClick={save}>
              Save guide
            </button>
          </div>
        )}
        {error && <p className="error">{error}</p>}
      </SettingsCardBody>
    </SettingsCard>
  );
}

export function learnedFrom(voice: SlackVoice | null): string {
  if (!voice) return "No guide yet.";
  if (!voice.learned_at) return "Written by you.";
  return `Learned from ${voice.messages} messages on ${new Date(voice.learned_at * 1000).toLocaleDateString()}.`;
}
