//! What a bundle's worker is told about the tickets nested under its lead, and what its report says of each one.

use super::*;

/// What the first message of a bundle's worker adds after its lead's: the tickets nested under the lead (`bundle`), each
/// with its brief (`brief`), done on the lead's branch and in its pull request, and how to report each one. Empty for no
/// tickets.
pub(super) fn bundle_prompt(bundle: &[QueueItem], brief: &dyn Fn(i64) -> String) -> String {
    if bundle.is_empty() {
        return String::new();
    }
    let mut p = String::from(
        "\nThis item leads a bundle: you also do each ticket below, on this item's branch and in its pull request.\n\
         1. Do this item and every ticket below on the same branch, in one pull request.\n\
         2. Put the ticket's number, as `T<number>`, in the title of each commit for a ticket below.\n\
         3. Give each ticket a short section of its own in the pull request's description.\n\
         4. When you cannot do a ticket, leave it out of the pull request, with none of its commits, and carry on with the rest.\n\
         5. Report `done`, then this item's pull request number on the second line, then one line per ticket: `T<number> done`, or `T<number> failed: <why>`. Write these numbers as shown, not as links.\n",
    );
    for item in bundle {
        p.push_str(&format!(
            "\nTicket T{}:\n\nDescription: {}\n\n{}\n\nThe ticket as the user wrote it:\n\n{}\n",
            item.id,
            item.description.as_deref().unwrap_or_default(),
            brief(item.id).trim(),
            item.text.trim()
        ));
        p.push_str(&image_list(&item.images));
    }
    p
}

/// Why a nested ticket went back to Todo when its lead's worker finished without a line about it.
pub(super) const NOTHING_REPORTED: &str = "The bundle's worker reported nothing for this ticket.";

/// What a bundle's `report` says about ticket `id`: Ok with the pull request it is in, or Err with why it is in none.
/// `T<id> done` puts it in the lead's pull request `lead_pr`. A worker started before bundles shared one pull request
/// may still report `T<id> #<n>`, its own pull request stacked on the lead's.
pub(super) fn nested_outcome(report: &str, id: i64, lead_pr: Option<i64>) -> Result<i64, String> {
    let Some(line) = report.lines().find(|l| names_ticket(l, id)) else {
        return Err(NOTHING_REPORTED.into());
    };
    let could_not = || format!("The bundle's worker could not do it: {}", line.trim());
    if line.contains("failed") {
        return Err(could_not());
    }
    let done = line.split(|c: char| !c.is_alphanumeric()).any(|w| w == "done");
    match (report_prs(line).first(), lead_pr) {
        (Some(&stacked), _) => Ok(stacked),
        (None, Some(lead_pr)) if done => Ok(lead_pr),
        (None, None) if done => Err("The bundle's worker opened no pull request.".into()),
        _ => Err(could_not()),
    }
}

/// Whether report line `line` names ticket `id` as `T<id>` standing alone, as a word or inside a markdown link.
fn names_ticket(line: &str, id: i64) -> bool {
    let mark = format!("T{id}");
    line.match_indices(&mark).any(|(at, _)| {
        let after = &line[at + mark.len()..];
        !line[..at].ends_with(|c: char| c.is_alphanumeric()) && !after.starts_with(|c: char| c.is_ascii_digit())
    })
}
