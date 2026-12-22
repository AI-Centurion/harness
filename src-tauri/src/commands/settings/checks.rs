//! Refusing bad pool sizes before a save.

use super::*;

/// Refuses no agents in parallel and a working tree total outside `TREES_MIN` to `TREES_MAX`.
pub(super) fn refuse_bad_pool_sizes(
    agents_at_once: usize,
    working_trees_total: usize,
) -> Result<(), String> {
    if agents_at_once == 0 {
        return Err("Agents in parallel must be at least 1.".into());
    }
    if !(queue::TREES_MIN..=queue::TREES_MAX).contains(&working_trees_total) {
        return Err(format!(
            "Working trees must be {} to {}.",
            queue::TREES_MIN,
            queue::TREES_MAX
        ));
    }
    Ok(())
}
