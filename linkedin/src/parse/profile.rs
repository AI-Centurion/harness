//! The signed-in member, from `/voyager/api/me`.

use serde_json::Value;

use super::text_of;

#[derive(Debug, PartialEq)]
pub struct Profile {
    /// `urn:li:fsd_profile:…`, as the messaging requests name the member.
    pub urn: String,
    pub name: String,
}

pub fn profile(answer: &Value) -> Option<Profile> {
    let mini = &answer["miniProfile"];
    let urn = mini["dashEntityUrn"]
        .as_str()
        .map(String::from)
        .or_else(|| {
            let id = mini["entityUrn"]
                .as_str()?
                .strip_prefix("urn:li:fs_miniProfile:")?;
            Some(format!("urn:li:fsd_profile:{id}"))
        })?;
    let name = format!(
        "{} {}",
        text_of(&mini["firstName"]),
        text_of(&mini["lastName"])
    )
    .trim()
    .to_string();
    Some(Profile { urn, name })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_profile_urn_comes_from_the_dash_urn_or_the_mini_profile() {
        let dash = json!({ "miniProfile": { "firstName": "Will", "lastName": "Hart", "dashEntityUrn": "urn:li:fsd_profile:ME" } });
        assert_eq!(
            profile(&dash),
            Some(Profile {
                urn: "urn:li:fsd_profile:ME".into(),
                name: "Will Hart".into()
            })
        );
        let mini = json!({ "miniProfile": { "firstName": "Will", "entityUrn": "urn:li:fs_miniProfile:ME" } });
        assert_eq!(
            profile(&mini).map(|p| p.urn),
            Some("urn:li:fsd_profile:ME".into())
        );
        assert_eq!(profile(&json!({ "status": 401 })), None);
    }
}
