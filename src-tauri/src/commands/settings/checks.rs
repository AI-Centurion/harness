//! Refusing an unknown model, bad pool sizes and unknown modes before a save.

use super::*;

/// Refuses a model that is neither one of `tmux::MODELS` nor empty (Claude Code's default).
pub(super) fn refuse_unknown_model(model: &str) -> Result<(), String> {
    if !model.is_empty() && !tmux::MODELS.contains(&model) {
        return Err(format!("Unknown model {model}."));
    }
    Ok(())
}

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

/// Refuses a permission mode outside PERMISSION_MODES (empty is none) and an agent mode outside AGENT_MODES.
pub(super) fn refuse_unknown_modes(permission_mode: &str, agent_mode: &str) -> Result<(), String> {
    if !permission_mode.is_empty() && !PERMISSION_MODES.contains(&permission_mode) {
        return Err(format!("Unknown permission mode {permission_mode}."));
    }
    if !AGENT_MODES.contains(&agent_mode) {
        return Err(format!("Unknown agent mode {agent_mode}."));
    }
    Ok(())
}
