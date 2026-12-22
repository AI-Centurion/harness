//! Refusing bad pool sizes and an unknown permission mode before a save.

use super::*;

/// Refuses no agents in parallel and a working tree total outside `TREES_MIN` to `TREES_MAX`.
pub(super) fn refuse_bad_pool_sizes(agents_at_once: usize, working_trees_total: usize) -> Result<(), String> {
    if agents_at_once == 0 {
        return Err("Agents in parallel must be at least 1.".into());
    }
    if !(queue::TREES_MIN..=queue::TREES_MAX).contains(&working_trees_total) {
        return Err(format!("Working trees must be {} to {}.", queue::TREES_MIN, queue::TREES_MAX));
    }
    Ok(())
}

/// Refuses a permission mode outside PERMISSION_MODES (empty is none).
pub(super) fn refuse_unknown_permission_mode(permission_mode: &str) -> Result<(), String> {
    if !permission_mode.is_empty() && !PERMISSION_MODES.contains(&permission_mode) {
        return Err(format!("Unknown permission mode {permission_mode}."));
    }
    Ok(())
}
