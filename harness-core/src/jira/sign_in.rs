//! Checking an email and an API token against a site.

use super::request::{get, get_public, Failure};
use super::{site::site_address, Account, Login};

/// Signs in to the site `typed_site` names and reads who the user is; an error says what to correct.
///
/// A token limited to some scopes is refused by the site itself and works only through Atlassian's gateway, so a
/// refused token is tried there too.
pub fn sign_in(typed_site: &str, email: &str, token: &str) -> Result<Account, String> {
    let site = site_address(typed_site)?;
    let (email, token) = (email.trim(), token.trim());
    if email.is_empty() || token.is_empty() {
        return Err("Enter the email you sign in to Jira with and an API token.".into());
    }
    let account = |api: String| Account {
        site: site.clone(),
        email: email.into(),
        name: String::new(),
        api,
    };
    let signed_in = match named(account(site.clone()), token) {
        Err(Failure::SignIn) => {
            let tenant = get_public(&format!("{site}/_edge/tenant_info"))?;
            let cloud_id = tenant["cloudId"]
                .as_str()
                .ok_or_else(|| format!("{site} is not a Jira Cloud site."))?;
            named(
                account(format!("https://api.atlassian.com/ex/jira/{cloud_id}")),
                token,
            )
        }
        other => other,
    };
    signed_in.map_err(|failure| match failure {
        Failure::SignIn => "Jira did not accept this email and API token.".into(),
        other => other.into(),
    })
}

/// `account` with the user's name, which Jira gives only when it takes the sign-in.
fn named(account: Account, token: &str) -> Result<Account, Failure> {
    let login = Login {
        account,
        token: token.into(),
    };
    let user = get(&login, "/rest/api/3/myself", &[])?;
    let name = user["displayName"]
        .as_str()
        .unwrap_or(&login.account.email)
        .to_string();
    Ok(Account {
        name,
        ..login.account
    })
}
