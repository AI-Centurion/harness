import { invoke } from "../transport";
import { HelpTip } from "../HelpTip";
import { HELP_LINKS } from "../helpLinks";

// The button that has GitHub create the App in the browser, or Cancel while Harness waits for the browser to come back.
export function SetUpGitHub({ waiting, disabled, setUp }: { waiting: boolean; disabled: boolean; setUp: () => void }) {
  return (
    <div className="settings-row">
      {waiting ? (
        <>
          <span className="muted">Waiting for you to create the App on GitHub's page in your browser…</span>
          <button className="close" onClick={() => void invoke("cancel_github_app_creation")}>
            Cancel
          </button>
        </>
      ) : (
        <button className="primary" disabled={disabled} onClick={setUp}>
          Set up GitHub
        </button>
      )}
      <HelpTip about="Set up GitHub" links={[HELP_LINKS.githubApp]}>
        <p>
          Harness opens GitHub in your browser with a private App filled in: read and write access to Contents and Pull requests, read
          access to Actions and Checks. Create it, then install it on the repository. Its key stays in this Mac's Keychain.
        </p>
        <p>
          The App belongs to the repository's owner and installs only on that account. For an organisation's repository, you must be allowed
          to create Apps there.
        </p>
      </HelpTip>
    </div>
  );
}
