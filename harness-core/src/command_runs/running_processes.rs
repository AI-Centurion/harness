//! The tree of processes at one look, and which of them belong to a command.

use super::*;

/// The processes running at one look.
pub(super) struct RunningProcesses<'a> {
    pub(super) processes: &'a dyn Processes,
    ids: HashSet<i32>,
    children: HashMap<i32, Vec<i32>>,
}

impl RunningProcesses<'_> {
    pub(super) fn new(processes: &dyn Processes) -> RunningProcesses<'_> {
        let (mut ids, mut children) = (HashSet::new(), HashMap::<i32, Vec<i32>>::new());
        for process in processes.list() {
            ids.insert(process.id);
            children.entry(process.parent).or_default().push(process.id);
        }
        RunningProcesses {
            processes,
            ids,
            children,
        }
    }

    pub(super) fn is_running(&self, id: i32) -> bool {
        self.ids.contains(&id)
    }

    fn children_of(&self, id: i32) -> &[i32] {
        self.children.get(&id).map_or(&[], Vec::as_slice)
    }

    /// The first process of `started`, not one in `taken`, which are other commands'.
    pub(super) fn root_of(&self, started: &StartedCommand, taken: &HashSet<i32>) -> Option<i32> {
        match started.root {
            RootProcess::Id(id) => self.is_running(id).then_some(id),
            RootProcess::ChildOf { parent } => {
                let command = letters_and_digits(&started.command);
                let holds_command = |id: &i32| {
                    self.processes
                        .arguments(*id)
                        .is_some_and(|a| letters_and_digits(&a).contains(&command))
                };
                self.children_of(parent)
                    .iter()
                    .copied()
                    .filter(|id| !taken.contains(id))
                    .find(holds_command)
            }
        }
    }

    /// What process `root` and every process below it use.
    pub(super) fn usage_under(&self, root: i32) -> Vec<(i32, ProcessUsage)> {
        let mut ids = vec![root];
        let mut next = 0;
        while let Some(&id) = ids.get(next) {
            // The list is not read in one instant, so a reused id could make it loop.
            let new: Vec<i32> = self
                .children_of(id)
                .iter()
                .copied()
                .filter(|c| !ids.contains(c))
                .collect();
            ids.extend(new);
            next += 1;
        }
        ids.into_iter()
            .filter_map(|id| Some((id, self.processes.usage(id)?)))
            .collect()
    }
}

/// `text` without its quotes, backslashes and spaces, which the agent changes when it hands a command to the shell.
fn letters_and_digits(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).collect()
}
