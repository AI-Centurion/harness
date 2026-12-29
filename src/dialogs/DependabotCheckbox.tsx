// Whether the project shows Dependabot's pull requests for the repositories and folders being added. Project settings >
// Pull requests changes it later, folder by folder.
export function DependabotCheckbox({ checked, disabled, onChange }: { checked: boolean; disabled?: boolean; onChange: (checked: boolean) => void }) {
  return (
    <label className="dependabot-checkbox">
      <input type="checkbox" checked={checked} disabled={disabled} onChange={(e) => onChange(e.target.checked)} /> Show Dependabot pull requests
    </label>
  );
}
