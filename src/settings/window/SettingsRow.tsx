import { type ReactNode, useId } from "react";
import { SettingsIcon, type SettingsIconName } from "./SettingsIcon";

// One line of a card: an icon, the name, `help` right after it, and the control or value (`children`) at its end.
// `htmlFor` is the id of the control the name labels. `note` is a quieter line under the name. On the phone a `wide`
// row's control goes under the name.
export function SettingsRow(props: {
  icon?: SettingsIconName;
  name: ReactNode;
  htmlFor?: string;
  note?: ReactNode;
  help?: ReactNode;
  wide?: boolean;
  children?: ReactNode;
}) {
  const { icon, name, htmlFor, note, help, wide, children } = props;
  return (
    <div className="settings-line" data-wide={wide || undefined}>
      {icon && <SettingsIcon name={icon} />}
      <span className="settings-line-name">
        {htmlFor ? <label htmlFor={htmlFor}>{name}</label> : <span>{name}</span>}
        {note && <small>{note}</small>}
      </span>
      {help}
      {children && <div className="settings-end">{children}</div>}
    </div>
  );
}

type SwitchProps = { on: boolean; disabled?: boolean; describedBy?: string; setOn: (on: boolean) => void };

export function Switch({ on, disabled, describedBy, setOn, ...name }: SwitchProps & ({ id: string } | { "aria-label": string })) {
  return (
    <input
      type="checkbox"
      role="switch"
      className="switch"
      {...name}
      aria-describedby={describedBy}
      disabled={disabled}
      checked={on}
      onChange={(e) => setOn(e.target.checked)}
    />
  );
}

// A row that is switched on or off.
export function SwitchRow({ icon, name, help, note, ...control }: { icon: SettingsIconName; name: string; help?: ReactNode; note?: ReactNode } & SwitchProps) {
  const id = useId();
  return (
    <SettingsRow icon={icon} name={name} htmlFor={id} help={help} note={note}>
      <Switch id={id} {...control} />
    </SettingsRow>
  );
}
