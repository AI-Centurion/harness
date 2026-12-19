import { useState } from "react";
import { invoke } from "./transport";
import { DictatedTextarea } from "./dictation";
import { type Asked } from "./util";
import { Markdown } from "./markdown";
import { useSavedAsk } from "./askSaved";

// An agent's unanswered question at the end of its log: a button per choice and, for a single choice, a field for
// another answer, with several questions in tabs. Submitting presses the keys in its terminal (`answer_question`); a
// lone single choice answers on click. Dismiss presses Escape there (`interrupt_pane`), which turns the question down.
// With `onSubmit`, no terminal: the answers go to it as text, one per question, and the card has no Dismiss; it
// resolves false when they were not taken.
export function AskCard({ asked, pane, project, onSubmit }: { asked: Asked; pane?: string | null; project?: string | null; onSubmit?: (answers: string[]) => Promise<boolean> }) {
  const questions = asked.questions;
  const [picks, setPicks] = useState<number[][]>(() => questions.map(() => []));
  const [other, setOther] = useState<string[]>(() => questions.map(() => ""));
  const [tab, setTab] = useState(0);
  // Half-finished answers are saved in the project's state; with `onSubmit` there is no project to save in.
  const saved = useSavedAsk(onSubmit ? null : project, `ask:${pane}:${asked.time || questions[0]?.question}`, questions, (s) => {
    setPicks(s.picks);
    setOther(s.other);
    setTab(s.tab);
  });
  const [sending, setSending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const sendAnswers = (chosen: number[][], typed: string[]) => {
    if (onSubmit) {
      setSending(true);
      onSubmit(answerTexts(questions, chosen, typed)).then((ok) => ok || setSending(false));
      return;
    }
    if (!pane) return;
    setSending(true);
    setError(null);
    // Stays disabled once answered, until the card goes with the next poll: a second answer could land on a later prompt.
    invoke("answer_question", { pane, answers: buildAnswers(questions, chosen, typed, asked.screen) })
      .then(saved.clear)
      .catch((e) => {
        setError(String(e));
        setSending(false);
      });
  };
  const lone = questions.length === 1 && !questions[0].multiSelect;
  const pick = (i: number, n: number) => {
    const nextPicks = replaceAt(picks, i, pickChoice(picks[i], n, questions[i].multiSelect));
    const nextOther = questions[i].multiSelect ? other : replaceAt(other, i, "");
    setPicks(nextPicks);
    setOther(nextOther);
    if (lone) sendAnswers(nextPicks, nextOther);
    else {
      const next = questions[i].multiSelect ? -1 : nextUnanswered(answeredOf(nextPicks, nextOther), i);
      if (next >= 0) setTab(next);
      saved.save({ picks: nextPicks, other: nextOther, tab: next >= 0 ? next : tab }, true);
    }
  };
  const answeredOf = (chosen: number[][], typed: string[]) => questions.map((q, i) => isAllAnswered([q], [chosen[i]], [typed[i]]));
  const goToUnanswered = (answered: boolean[], from: number) => {
    const next = nextUnanswered(answered, from);
    if (next >= 0) setTab(next);
  };
  const typeOther = (i: number, text: string) => {
    const nextOther = replaceAt(other, i, text);
    const nextPicks = replaceAt(picks, i, []);
    setOther(nextOther);
    setPicks(nextPicks);
    saved.save({ picks: nextPicks, other: nextOther, tab }, false);
  };
  const openTab = (i: number) => {
    setTab(i);
    saved.save({ picks, other, tab: i }, true);
  };
  const dismiss = () => {
    if (!pane) return;
    setSending(true);
    setError(null);
    invoke("interrupt_pane", { pane })
      .then(saved.clear)
      .catch((e) => {
        setError(String(e));
        setSending(false);
      });
  };
  const answered = answeredOf(picks, other);
  const unanswered = answered.filter((a) => !a).length;
  const locked = sending || (!pane && !onSubmit);
  const tabbed = questions.length > 1;
  return (
    <div className="log-message ask">
      {tabbed && <AskTabs questions={questions} answered={answered} tab={tab} onTab={openTab} />}
      {questions.map((q, i) => (
        <AskFieldset
          key={i}
          hidden={tabbed && i !== tab}
          question={q}
          picked={picks[i]}
          other={other[i]}
          disabled={locked}
          screen={asked.screen}
          onPick={(n) => pick(i, n)}
          onOther={(text) => typeOther(i, text)}
          onEnter={() => (unanswered === 0 ? sendAnswers(picks, other) : goToUnanswered(answered, i))}
        />
      ))}
      <div className="ask-buttons">
        <AskSubmitButton lone={lone} typed={other[0]} unanswered={unanswered} sending={sending} locked={locked} onClick={() => sendAnswers(picks, other)} />
        {!onSubmit && (
          <button className="close secondary" disabled={locked} title="Close the question without answering it" onClick={dismiss}>
            Dismiss
          </button>
        )}
      </div>
      {!pane && !onSubmit && <p className="muted">This agent has no terminal of its own, so the question cannot be answered here.</p>}
      {error && <p className="error" role="alert">{error}</p>}
    </div>
  );
}

type AskQuestion = Asked["questions"][number];

// What `answer_question` presses for each question. An answer typed in the field is the choice after the listed ones,
// Claude Code's "Type something." line.
function buildAnswers(questions: AskQuestion[], picks: number[][], other: string[], screen: boolean | undefined) {
  return questions.map((q, i) => (!q.multiSelect && other[i].trim() ? { picks: [q.options.length + 1], text: other[i] } : { picks: picks[i], multi: q.multiSelect, screen }));
}

// Each question's answer as text: the labels of its picked choices, or the answer typed in its field.
function answerTexts(questions: AskQuestion[], picks: number[][], other: string[]) {
  return questions.map((q, i) => other[i].trim() || picks[i].map((n) => q.options[n - 1]?.label).join(", "));
}

// `xs` with item `i` replaced by `x`.
function replaceAt<T>(xs: T[], i: number, x: T) {
  return xs.map((y, j) => (j === i ? x : y));
}

// Whether every question has a choice or, for a single choice, an answer typed in the field.
function isAllAnswered(questions: AskQuestion[], picks: number[][], other: string[]) {
  return questions.every((q, i) => picks[i].length > 0 || (!q.multiSelect && other[i].trim()));
}

// The card's Submit button, counting the questions still unanswered. A lone single choice answers on click, so it has
// the button only for an answer typed in the field (`typed`, the first question's).
function AskSubmitButton({ lone, typed, unanswered, sending, locked, onClick }: {
  lone: boolean;
  typed: string;
  unanswered: number;
  sending: boolean;
  locked: boolean;
  onClick: () => void;
}) {
  if (lone && !typed.trim()) return null;
  return (
    <button className="close primary" disabled={unanswered > 0 || locked} onClick={onClick}>
      {sending ? "Submitting…" : unanswered > 0 ? `Submit (${unanswered})` : "Submit"}
    </button>
  );
}

// The first unanswered question after `from`, wrapping round to `from` itself; -1 when every question is answered.
function nextUnanswered(answered: boolean[], from: number) {
  for (let k = 1; k <= answered.length; k++) {
    const i = (from + k) % answered.length;
    if (!answered[i]) return i;
  }
  return -1;
}

// A question's choices after choice `n` is clicked: toggled in a multiple choice question, the only one in a single one.
function pickChoice(picked: number[], n: number, multi: boolean) {
  if (!multi) return [n];
  return picked.includes(n) ? picked.filter((c) => c !== n) : [...picked, n];
}

// The tabs of a card with several questions, one per question, each ticked once it has an answer. Left and Right move
// between them.
function AskTabs({ questions, answered, tab, onTab }: { questions: AskQuestion[]; answered: boolean[]; tab: number; onTab: (i: number) => void }) {
  return (
    <div className="ask-tabs" role="tablist" aria-label="Questions">
      {questions.map((q, i) => (
        <button
          key={i}
          role="tab"
          aria-selected={i === tab}
          tabIndex={i === tab ? 0 : -1}
          onClick={() => onTab(i)}
          onKeyDown={(e) => {
            const step = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
            if (!step) return;
            const next = (i + step + questions.length) % questions.length;
            onTab(next);
            (e.currentTarget.parentElement?.children[next] as HTMLElement | undefined)?.focus();
          }}
        >
          {answered[i] && "✓ "}
          {q.header || `Question ${i + 1}`}
        </button>
      ))}
    </div>
  );
}

// One question of an AskCard: its choices and, for a single choice not shown on screen, the field for another answer.
function AskFieldset({ hidden, question, picked, other, disabled, screen, onPick, onOther, onEnter }: {
  hidden: boolean;
  question: AskQuestion;
  picked: number[];
  other: string;
  disabled: boolean;
  screen: boolean | undefined;
  onPick: (n: number) => void;
  onOther: (text: string) => void;
  onEnter: () => void;
}) {
  return (
    <fieldset disabled={disabled} hidden={hidden}>
      <legend className="log-from">{question.header || "Question"}</legend>
      <Markdown text={question.question} />
      <div className="ask-choices">
        {question.options.map((c, n) => (
          <AskChoice key={n} choice={c} multi={question.multiSelect} pressed={picked.includes(n + 1)} onClick={() => onPick(n + 1)} />
        ))}
      </div>
      {!question.multiSelect && !screen && (
        <DictatedTextarea
          className="ask-other"
          rows={2}
          aria-label={`Other answer to: ${question.question}`}
          placeholder="Other (Shift+Enter for a new line)"
          value={other}
          disabled={disabled}
          onValue={onOther}
          onKeyDown={(e) => {
            if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
              e.preventDefault();
              onEnter();
            }
          }}
        />
      )}
    </fieldset>
  );
}

// A choice's button: a box to tick in a multiple choice question, its description after the label and as its tooltip.
function AskChoice({ choice, multi, pressed, onClick }: { choice: AskQuestion["options"][number]; multi: boolean; pressed: boolean; onClick: () => void }) {
  return (
    <button className="close" aria-pressed={pressed} title={choice.description || undefined} onClick={onClick}>
      {multi && (pressed ? "☑ " : "☐ ")}
      {choice.label}
      {choice.description && <span className="muted"> — {choice.description}</span>}
    </button>
  );
}
