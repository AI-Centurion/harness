//! Votes started in a chat, their ballots and results.

use super::*;

/// A chat question put to a vote and not yet closed, for the popup that asks each person in its chat to vote.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OpenVote {
    pub id: i64,
    /// The chat line the question is.
    pub message_id: i64,
    pub question: String,
    pub choices: Vec<String>,
    /// The name of who started the vote.
    pub name: String,
    pub ends_at: String,
    /// The logins of those who have voted.
    pub voted: Vec<String>,
}

/// How a vote ended: each choice with the names of those who chose it, in the order the choices were given, and, when
/// the time ran out first, the names of those in the chat who did not vote.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VoteResult {
    pub question: String,
    /// The time limit ended the vote, not the last ballot.
    pub timed_out: bool,
    pub tallies: Vec<Tally>,
    pub missed: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tally {
    pub choice: String,
    pub voters: Vec<String>,
}

/// The most choices a vote may offer, and the longest time limit, in minutes (a day).
pub const MAX_CHOICES: usize = 10;
pub const MAX_VOTE_MINUTES: i64 = 24 * 60;

/// Puts chat `chat`'s line `message_id`'s question to a vote among `choices` for `minutes`, started by `login` `name`;
/// `owner_name` names the owner among those who did not vote. A line is put to one vote at a time.
pub fn start_vote(
    c: &Connection,
    chat: i64,
    message_id: i64,
    choices: &[String],
    minutes: i64,
    login: &str,
    name: &str,
    owner_name: &str,
) -> Result<OpenVote, String> {
    let choices = vote_choices(choices)?;
    if !(1..=MAX_VOTE_MINUTES).contains(&minutes) {
        return Err(format!(
            "Give a time limit of 1 to {MAX_VOTE_MINUTES} minutes."
        ));
    }
    open_chat(c, chat)?;
    let question = message(c, message_id)?;
    if question.chat_id != chat {
        return Err(format!("No chat message {message_id}."));
    }
    if !matches!(question.kind.as_str(), "message" | "claude") {
        return Err("Only a message can be put to a vote.".into());
    }
    if open_votes(c, chat)?
        .iter()
        .any(|v| v.message_id == message_id)
    {
        return Err("That question is being voted on already.".into());
    }
    c.execute(
        "INSERT INTO chat_votes (chat_id, message_id, question, choices, started_by, name, owner_name, ends_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, strftime('%Y-%m-%dT%H:%M:%fZ', 'now', ?8))",
        params![chat, message_id, question.text, serde_json::to_string(&choices).map_err(|e| e.to_string())?, login, name, owner_name, format!("+{minutes} minutes")],
    )
    .map_err(err)?;
    open_vote(c, chat, c.last_insert_rowid())
}

/// `choices` trimmed: at least two, no more than `MAX_CHOICES`, none empty and no two the same.
pub(super) fn vote_choices(choices: &[String]) -> Result<Vec<String>, String> {
    let choices: Vec<String> = choices.iter().map(|c| c.trim().to_string()).collect();
    if choices.len() < 2 || choices.len() > MAX_CHOICES {
        return Err(format!("Give 2 to {MAX_CHOICES} choices."));
    }
    if choices.iter().any(String::is_empty) {
        return Err("A choice is empty: fill it in or remove it.".into());
    }
    if choices
        .iter()
        .enumerate()
        .any(|(i, choice)| choices[..i].contains(choice))
    {
        return Err("Two choices are the same.".into());
    }
    Ok(choices)
}

/// Chat `chat`'s votes not yet closed, oldest first.
pub fn open_votes(c: &Connection, chat: i64) -> Result<Vec<OpenVote>, String> {
    let mut stmt = c
        .prepare(
            "SELECT v.id, v.message_id, v.question, v.choices, v.name, v.ends_at,
                 (SELECT COALESCE(json_group_array(b.login), '[]') FROM chat_ballots b WHERE b.vote_id = v.id)
             FROM chat_votes v WHERE v.chat_id = ?1 AND v.closed_at IS NULL ORDER BY v.id",
        )
        .map_err(err)?;
    let rows = stmt
        .query_map([chat], |r| {
            Ok(OpenVote {
                id: r.get(0)?,
                message_id: r.get(1)?,
                question: r.get(2)?,
                choices: from_json(3, &r.get::<_, String>(3)?)?,
                name: r.get(4)?,
                ends_at: r.get(5)?,
                voted: from_json(6, &r.get::<_, String>(6)?)?,
            })
        })
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

pub(super) fn open_vote(c: &Connection, chat: i64, id: i64) -> Result<OpenVote, String> {
    open_votes(c, chat)?
        .into_iter()
        .find(|v| v.id == id)
        .ok_or_else(|| "That vote has ended.".into())
}

/// Records `login` `name`'s `choice` in chat `chat`'s vote `id`. One ballot each, while the vote is open.
pub fn cast_ballot(
    c: &Connection,
    chat: i64,
    id: i64,
    login: &str,
    name: &str,
    choice: &str,
) -> Result<(), String> {
    let vote = open_vote(c, chat, id)?;
    if !vote.choices.iter().any(|ch| ch == choice) {
        return Err(format!("{choice} is not one of the choices."));
    }
    if vote.voted.iter().any(|l| l == login) {
        return Err("You have voted on this already.".into());
    }
    c.execute(
        "INSERT INTO chat_ballots (vote_id, login, name, choice) VALUES (?1, ?2, ?3, ?4)",
        params![id, login, name, choice],
    )
    .map(drop)
    .map_err(err)
}

/// Everyone in chat `chat` but its Claude, as (login, name): the owner, named `owner_name`, then the people invited.
pub(super) fn participants(
    c: &Connection,
    chat: i64,
    owner_name: &str,
) -> Result<Vec<(String, String)>, String> {
    let guests = invites(c, chat)?.into_iter().map(|i| (i.login, i.name));
    Ok(std::iter::once((OWNER.to_string(), owner_name.to_string()))
        .chain(guests)
        .collect())
}

/// Whether everyone in chat `chat` has voted in its open vote `id`.
pub fn everyone_voted(c: &Connection, chat: i64, id: i64) -> Result<bool, String> {
    let vote = open_vote(c, chat, id)?;
    let owner_name: String = c
        .query_row(
            "SELECT owner_name FROM chat_votes WHERE id = ?1",
            [id],
            |r| r.get(0),
        )
        .map_err(err)?;
    Ok(participants(c, chat, &owner_name)?
        .iter()
        .all(|(login, _)| vote.voted.contains(login)))
}

/// Closes chat `chat`'s vote `id` and posts its result to the chat, as a `vote` line from who started it. `timed_out`:
/// the time limit ended it, so the result names those in the chat who did not vote.
pub fn close_vote(
    c: &Connection,
    chat: i64,
    id: i64,
    timed_out: bool,
) -> Result<ChatMessage, String> {
    let vote = open_vote(c, chat, id)?;
    let (login, owner_name): (String, String) = c
        .query_row(
            "SELECT started_by, owner_name FROM chat_votes WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(err)?;
    let missed = if timed_out {
        participants(c, chat, &owner_name)?
            .into_iter()
            .filter(|(l, _)| !vote.voted.contains(l))
            .map(|(_, name)| name)
            .collect()
    } else {
        Vec::new()
    };
    let tallies = tallies(&vote.choices, &ballots(c, id)?);
    let result = VoteResult {
        question: vote.question,
        timed_out,
        tallies,
        missed,
    };
    let tx = c.unchecked_transaction().map_err(err)?;
    tx.execute(
        &format!("UPDATE chat_votes SET closed_at = {NOW}, result = ?2 WHERE id = ?1"),
        params![
            id,
            serde_json::to_string(&result).map_err(|e| e.to_string())?
        ],
    )
    .map_err(err)?;
    tx.execute(
        &format!("INSERT INTO chat_messages (chat_id, author, name, text, at, kind, vote_id) VALUES (?1, ?2, ?3, '', {NOW}, 'vote', ?4)"),
        params![chat, login, vote.name, id],
    )
    .map_err(err)?;
    let line = tx.last_insert_rowid();
    tx.commit().map_err(err)?;
    message(c, line)
}

/// Vote `id`'s ballots in the order they were cast, as (voter's name, choice).
pub(super) fn ballots(c: &Connection, id: i64) -> Result<Vec<(String, String)>, String> {
    let mut stmt = c
        .prepare("SELECT name, choice FROM chat_ballots WHERE vote_id = ?1 ORDER BY rowid")
        .map_err(err)?;
    let rows = stmt
        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// Each of `choices`, in order, with the names of those whose ballot chose it.
pub(super) fn tallies(choices: &[String], ballots: &[(String, String)]) -> Vec<Tally> {
    choices
        .iter()
        .map(|choice| Tally {
            choice: choice.clone(),
            voters: ballots
                .iter()
                .filter(|(_, chose)| chose == choice)
                .map(|(name, _)| name.clone())
                .collect(),
        })
        .collect()
}

/// Closes chat `chat`'s open votes whose time limit has passed, posting each result.
pub fn close_due_votes(c: &Connection, chat: i64) -> Result<(), String> {
    let mut stmt = c.prepare(&format!("SELECT id FROM chat_votes WHERE chat_id = ?1 AND closed_at IS NULL AND ends_at <= {NOW} ORDER BY id")).map_err(err)?;
    let due: Vec<i64> = stmt
        .query_map([chat], |r| r.get(0))
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?;
    due.into_iter()
        .try_for_each(|id| close_vote(c, chat, id, true).map(drop))
}
