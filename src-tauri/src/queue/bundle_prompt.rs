//! What a bundle's worker is told about the tickets nested under its lead, and how its report gives each one's pull
//! request.

use super::*;

/// What the first message of a bundle's worker adds after its lead's: the tickets nested under the lead, each with
/// the branch it gets (`bundle`), its brief (`brief`), and how to report each one's pull request. Empty for no tickets.
pub(super) fn bundle_prompt(
    lead_branch: &str,
    bundle: &[(QueueItem, String)],
    brief: &dyn Fn(i64) -> String,
) -> String {
    if bundle.is_empty() {
        return String::new();
    }
    let mut p = format!(
        "\nThis item leads a bundle: in the same working tree, you also do each ticket below, on its own branch stacked on `{lead_branch}`.\n\
         1. Do this item on `{lead_branch}` and open its pull request against the default branch.\n\
         2. Then, for each ticket in order, start its branch from `{lead_branch}`, do it, push it, and open its pull request with `gh pr create --base {lead_branch}`.\n\
         3. When you cannot do a ticket, leave it and carry on with the rest.\n\
         4. Report `done`, then this item's pull request number on the second line, then one line per ticket: `T<number> #<pull request>`, or `T<number> failed: <why>`.\n"
    );
    for (item, branch) in bundle {
        p.push_str(&format!(
            "\nTicket T{}, on branch `{branch}`:\n\nDescription: {}\n\n{}\n\nThe ticket as the user wrote it:\n\n{}\n",
            item.id,
            item.description.as_deref().unwrap_or_default(),
            brief(item.id).trim(),
            item.text.trim()
        ));
        if !item.images.is_empty() {
            p.push_str("\nImages that come with it; Read each one:\n");
            item.images
                .iter()
                .for_each(|i| p.push_str(&format!("- {i}\n")));
        }
    }
    p
}

/// What a bundle's `report` says about ticket `id`: Ok with its pull request number from its `T<id> #<n>` line, or Err
/// with why it has none.
pub(super) fn nested_outcome(report: &str, id: i64) -> Result<i64, String> {
    let Some(line) = report.lines().find(|l| names_ticket(l, id)) else {
        return Err("The bundle's worker reported nothing for this ticket.".into());
    };
    match report_prs(line).first() {
        Some(&n) if !line.contains("failed") => Ok(n),
        _ => Err(format!(
            "The bundle's worker could not do it: {}",
            line.trim()
        )),
    }
}

/// Whether report line `line` names ticket `id` as `T<id>` standing alone, as a word or inside a markdown link.
fn names_ticket(line: &str, id: i64) -> bool {
    let mark = format!("T{id}");
    line.match_indices(&mark).any(|(at, _)| {
        let after = &line[at + mark.len()..];
        !line[..at].ends_with(|c: char| c.is_alphanumeric())
            && !after.starts_with(|c: char| c.is_ascii_digit())
    })
}
