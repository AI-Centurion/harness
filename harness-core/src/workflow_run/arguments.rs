//! What `harness-command workflow-run` was asked for.

/// Which runs to show.
#[derive(Debug, PartialEq)]
pub(super) enum Runs<'a> {
    Id(u64),
    /// The newest run of each workflow on this branch.
    Branch(&'a str),
    /// The same for the branch checked out in the current folder: neither a run id nor `--branch` was given.
    CurrentBranch,
}

#[derive(Debug, PartialEq)]
pub(super) struct Arguments<'a> {
    pub runs: Runs<'a>,
    /// `owner/name`; None for the current folder's repository.
    pub repository: Option<&'a str>,
    pub wait: bool,
}

/// Reads the arguments, in any order. `--repository` needs a run id or `--branch`, as the branch checked out here says
/// nothing about another repository.
pub(super) fn parse(args: &[String]) -> Result<Arguments<'_>, String> {
    let usage = || crate::usage("workflow-run");
    let (mut id, mut branch, mut repository, mut wait) = (None, None, None, false);
    let mut words = args.iter().map(String::as_str);
    while let Some(word) = words.next() {
        match word {
            "--wait" => wait = true,
            "--branch" if branch.is_none() => branch = Some(value(words.next()).ok_or_else(usage)?),
            "--repository" if repository.is_none() => repository = Some(value(words.next()).ok_or_else(usage)?),
            _ if id.is_none() && !word.starts_with('-') => id = Some(word.parse().map_err(|_| format!("{word} is not a run id, which is a number. For a branch's runs, use --branch {word}."))?),
            _ => return Err(usage()),
        }
    }
    if let Some(r) = repository.filter(|r| !r.split_once('/').is_some_and(|(owner, name)| crate::git::name_part(owner) && crate::git::name_part(name))) {
        return Err(format!("{r} is not a repository: write it as owner/name."));
    }
    let runs = match (id, branch) {
        (Some(_), Some(_)) => return Err(usage()),
        (Some(id), None) => Runs::Id(id),
        (None, Some(branch)) => Runs::Branch(branch),
        (None, None) if repository.is_some() => return Err("With --repository, also give a run id or --branch <branch>.".into()),
        (None, None) => Runs::CurrentBranch,
    };
    Ok(Arguments { runs, repository, wait })
}

/// The word after a flag, unless it is missing, empty or itself a flag.
fn value(word: Option<&str>) -> Option<&str> {
    word.filter(|w| !w.is_empty() && !w.starts_with('-'))
}
