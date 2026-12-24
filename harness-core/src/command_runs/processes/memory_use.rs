//! Which apps use the most memory, each app's processes added up.

use super::*;

/// How many users of memory `memory_use` lists.
const LISTED: usize = 6;

/// An app, or a group of Harness's agents, and the memory its processes use together. `name` is never a path or an argument.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct MemoryUser {
    pub name: String,
    pub bytes: u64,
}

#[derive(Debug, PartialEq)]
pub struct MemoryUse {
    /// The largest users, largest first.
    pub largest: Vec<MemoryUser>,
    /// How many processes the system refused to give the memory of, such as those of other users.
    pub unread_processes: usize,
}

/// The memory in use by app. A process in `group_names`, by process id, counts with all processes below it under that name
/// in place of its app's.
pub fn memory_use(processes: &dyn Processes, group_names: &HashMap<i32, &str>) -> MemoryUse {
    let list = processes.list();
    let by_id: HashMap<i32, &ProcessEntry> = list.iter().map(|p| (p.id, p)).collect();
    let (mut totals, mut unread_processes) = (HashMap::<String, u64>::new(), 0);
    for process in by_id.values() {
        let Some(usage) = processes.usage(process.id) else {
            unread_processes += 1;
            continue;
        };
        let name = group_name(process, &by_id, group_names).map_or_else(|| app_name(processes, process), String::from);
        *totals.entry(name).or_default() += usage.memory_bytes;
    }
    let mut largest: Vec<MemoryUser> = totals.into_iter().map(|(name, bytes)| MemoryUser { name, bytes }).collect();
    largest.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.name.cmp(&b.name)));
    largest.truncate(LISTED);
    MemoryUse { largest, unread_processes }
}

/// The name in `group_names` of `process` or of the nearest process above it that has one.
fn group_name<'a>(process: &ProcessEntry, by_id: &HashMap<i32, &ProcessEntry>, group_names: &HashMap<i32, &'a str>) -> Option<&'a str> {
    let line = std::iter::successors(Some(process), |p| by_id.get(&p.parent).copied());
    // The list is not read in one instant, so a reused id could make the line a loop.
    line.take(by_id.len()).find_map(|p| group_names.get(&p.id).copied())
}

/// The name of the app `process` belongs to: the outermost `.app` folder its program is in, so an app's helpers count as the app.
/// Outside an app, the program's own name.
fn app_name(processes: &dyn Processes, process: &ProcessEntry) -> String {
    let Some(program) = processes.program(process.id) else { return process.name.clone() };
    let app = program.iter().find_map(|folder| folder.to_str()?.strip_suffix(".app"));
    // The system cuts `process.name` short; the file has the whole name, unless the process goes by another one.
    let whole_name = program.file_name().and_then(|f| f.to_str()).filter(|f| f.starts_with(&process.name));
    app.or(whole_name).unwrap_or(&process.name).to_string()
}
