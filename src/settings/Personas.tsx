import { useState } from "react";
import { type Persona } from "../util";
import { type PersonaStore, type Settings } from "./types";
import { PersonaEditor } from "./PersonaEditor";
import { ConfirmPersonaDelete } from "./ConfirmPersonaDelete";
import { PersonaSummary } from "./PersonaSummary";
import { PluginMatrix } from "./PluginMatrix";
import { HelpTip } from "../HelpTip";

// The Personas section of Settings. An open persona is edited as a draft: its Save puts the draft in the list,
// Cancel drops it. The list is kept with the other settings and stored by the dialog's Save.
export function Personas({ settings, setSettings }: { settings: Settings | null; setSettings: (s: Settings) => void }) {
  // openAt: the open persona's place in the list, or -1 for one added and not yet saved.
  const [openAt, setOpenAt] = useState<number | null>(null);
  const [draft, setDraft] = useState<Persona | null>(null);
  const [deletingAt, setDeletingAt] = useState<number | null>(null);
  if (!settings) return null;
  const store = settings.personas;
  const setStore = (change: Partial<PersonaStore>) => setSettings({ ...settings, personas: { ...store, ...change } });
  const list = store.personas;
  const setList = (personas: Persona[]) => setStore({ personas });
  const close = () => {
    setOpenAt(null);
    setDraft(null);
  };
  const openPersona = (at: number, persona: Persona) => {
    setOpenAt(at);
    setDraft(persona);
  };
  const missingDefaults = settings.default_personas.filter((d) => !list.some((p) => p.name === d.name));
  return (
    <div className="accounts">
      <div className="settings-heading">
        <h3 id="personas-title">Personas</h3>
        <HelpTip about="Personas">
          <p>
            Most work on a project's queue, and the triager picks one for each new item. A short list of tools means an
            agent starts with less in its context than one with every tool.
          </p>
          <p>
            The ones marked Harness are Harness's own agents: you can change their instructions and model, but not their
            name or tools, and they cannot be deleted.
          </p>
          <p>Changes take effect when an agent next starts.</p>
        </HelpTip>
      </div>
      <p className="muted">
        Every kind of agent Harness starts, each with its own model, instructions and tools.
      </p>
      <ul className="list accounts-list" aria-labelledby="personas-title">
        {list.map((persona, i) => (
          <li key={i} className="settings-row">
            {deletingAt === i ? (
              <ConfirmPersonaDelete
                name={persona.name}
                onDelete={() => {
                  setList(list.filter((_, j) => j !== i));
                  setDeletingAt(null);
                  close();
                }}
                onCancel={() => setDeletingAt(null)}
              />
            ) : (
              <PersonaSummary persona={persona} hasNewer={!!store.newer[persona.name]} isOpen={openAt === i} onOpen={() => openPersona(i, persona)} onDelete={() => setDeletingAt(i)} />
            )}
          </li>
        ))}
      </ul>
      {draft && openAt !== null && (
        <PersonaEditor
          draft={draft}
          setDraft={setDraft}
          newer={store.newer[draft.name]}
          onTakeNewer={(newer) => {
            setStore({ personas: list.map((q, j) => (j === openAt ? newer : q)), newer: dropNewerDefault(store.newer, draft.name) });
            setDraft(newer);
          }}
          onKeepMine={() => setStore({ newer: dropNewerDefault(store.newer, draft.name) })}
          onCancel={close}
          onSave={() => {
            setSettings(applyPersonaDraft(settings, openAt, draft));
            close();
          }}
        />
      )}
      <div className="settings-row">
        <button
          className="close"
          onClick={() => {
            openPersona(-1, { name: "", description: "", model: "opus", tools: "Bash, Read, Edit, Write, SendMessage", body: "", role: "" });
          }}
        >
          Add persona
        </button>
        {missingDefaults.length > 0 && (
          <button className="close" onClick={() => setList([...list, ...missingDefaults])}>
            Restore {missingDefaults.map((d) => d.name).join(", ")}
          </button>
        )}
      </div>
      <PluginMatrix settings={settings} setSettings={setSettings} />
    </div>
  );
}

// The newer defaults without the one for `name`. Either choice settles a newer default: it is dropped from newer, and
// the save records the choice.
const dropNewerDefault = (newer: Record<string, Persona>, name: string) => Object.fromEntries(Object.entries(newer).filter(([newerName]) => newerName !== name));

// The settings with `draft` saved at place `at` in the persona list, or added at its end when `at` is -1.
function applyPersonaDraft(settings: Settings, at: number, draft: Persona): Settings {
  const list = settings.personas.personas;
  const personas = at >= 0 ? list.map((q, j) => (j === at ? draft : q)) : [...list, draft];
  // A renamed persona keeps the plugins its agents may load.
  const was = at >= 0 ? list[at].name : null;
  const { [was ?? ""]: kept, ...rest } = settings.plugins.allowed;
  const allowed = was !== null && was !== draft.name && kept ? { ...rest, [draft.name]: kept } : settings.plugins.allowed;
  return { ...settings, personas: { ...settings.personas, personas }, plugins: { ...settings.plugins, allowed } };
}
