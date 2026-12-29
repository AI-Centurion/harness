// Whether the project shows Dependabot's pull requests for the next repository or folder added on the new project page.
// Project settings > Pull requests changes it later, folder by folder.
export function DependabotCheckbox({ checked, onChange }: { checked: boolean; onChange: (checked: boolean) => void }) {
  return (
    <label className="dependabot-checkbox">
      <input type="checkbox" checked={checked} onChange={(e) => onChange(e.target.checked)} /> Show Dependabot pull requests
    </label>
  );
}
