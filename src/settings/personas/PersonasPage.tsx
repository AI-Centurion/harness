import { useState } from "react";
import { HelpTip } from "../../HelpTip";
import { type Persona } from "../../util";
import { type Settings } from "../types";
import { type SaveSettings } from "../useSavedSettings";
import { SettingsCard } from "../window/SettingsCard";
import { dropNewerDefault, savePersona, withoutPersona } from "./personaDraft";
import { PersonaEditor } from "./PersonaEditor";
import { PersonaRow } from "./PersonaRow";
import { PluginsCard } from "./PluginsCard";

const NEW_PERSONA: Persona = { name: "", description: "", model: "opus", tools: "Bash, Read, Edit, Write, SendMessage", body: "", role: "" };

// Every kind of agent Harness starts. An open persona takes the place of the lists and is edited as a draft: its Save
// stores it, and leaves it open when that fails; Cancel drops it.
export function PersonasPage({ settings, save }: { settings: Settings | null; save: SaveSettings }) {
  // `at`: the open persona's place in the list, or -1 for one added and not yet saved.
  const [open, setOpen] = useState<{ at: number; draft: Persona } | null>(null);
  if (!settings) return null;
  const store = settings.personas;
  const list = store.personas;

  if (open) {
    const { at, draft } = open;
    const newerWithout = dropNewerDefault(store.newer, draft.name);
    return (
      <PersonaEditor
        draft={draft}
        isNew={at < 0}
        edit={(change) => setOpen({ at, draft: { ...draft, ...change } })}
        newer={store.newer[draft.name]}
        onTakeNewer={(newer) => {
          void save({ personas: { personas: list.map((p, i) => (i === at ? newer : p)), newer: newerWithout } });
          setOpen({ at, draft: newer });
        }}
        onKeepMine={() => void save({ personas: { ...store, newer: newerWithout } })}
        onClose={() => setOpen(null)}
        onSave={async () => {
          if (await save(savePersona(settings, at, draft))) setOpen(null);
        }}
        onDelete={() => {
          void save(withoutPersona(settings, at));
          setOpen(null);
        }}
      />
    );
  }

  const missingDefaults = settings.default_personas.filter((d) => !list.some((p) => p.name === d.name));
  const rows = (harnessOwn: boolean) =>
    list.map(
      (persona, at) =>
        !!persona.role === harnessOwn && (
          <PersonaRow key={at} persona={persona} hasNewer={!!store.newer[persona.name]} onOpen={() => setOpen({ at, draft: persona })} />
        ),
    );
  return (
    <>
      <SettingsCard
        icon="person"
        tone="pr"
        title="Your personas"
        help={
          <HelpTip about="Your personas">
            <p>Agents that do your work, each with its own model, instructions and tools. The triager picks one for each new queue item.</p>
            <p>Changes take effect when an agent next starts.</p>
          </HelpTip>
        }
        end={
          <>
            {missingDefaults.length > 0 && (
              <button
                className="close"
                title={missingDefaults.map((d) => d.name).join(", ")}
                onClick={() => void save({ personas: { ...store, personas: [...list, ...missingDefaults] } })}
              >
                Restore {missingDefaults.length === 1 ? missingDefaults[0].name : `${missingDefaults.length} defaults`}
              </button>
            )}
            <button className="close" onClick={() => setOpen({ at: -1, draft: NEW_PERSONA })}>
              Add persona
            </button>
          </>
        }
      >
        {rows(false)}
      </SettingsCard>
      <SettingsCard
        icon="robot"
        tone="accent"
        title="Harness's own agents"
        help={
          <HelpTip about="Harness's own agents">
            You can change their instructions and model, but not their name or tools, and they cannot be deleted.
          </HelpTip>
        }
      >
        {rows(true)}
      </SettingsCard>
      <PluginsCard settings={settings} save={save} />
    </>
  );
}
