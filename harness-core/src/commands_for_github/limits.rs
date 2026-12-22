//! The limits a command must cross once to be worth moving to GitHub. The first three count even if GitHub is slower.

const GB: f64 = 1e9;
/// 5 GB really written: the record counts about half (command_runs/process_totals.rs).
const WRITTEN_BYTES: u64 = 2_500_000_000;
const KEPT_BYTES: u64 = 1_000_000_000;
const PROCESSOR_SECONDS: f64 = 300.0;
const SECONDS_SAVED: f64 = 30.0;

/// The most that any run of a command cost; None where nothing was measured.
pub struct HeaviestCosts {
    pub written_bytes: Option<u64>,
    pub processor_seconds: Option<f64>,
    pub kept_bytes: Option<u64>,
    pub seconds_saved: Option<f64>,
}

impl HeaviestCosts {
    /// The limits these costs cross, in words.
    pub fn limits_crossed(&self) -> Vec<String> {
        let written = self.written_bytes.filter(|b| *b >= WRITTEN_BYTES);
        let kept = self.kept_bytes.filter(|b| *b >= KEPT_BYTES);
        let processor = self.processor_seconds.filter(|s| *s >= PROCESSOR_SECONDS);
        let saved = self.seconds_saved.filter(|s| *s >= SECONDS_SAVED);
        [
            written.map(|b| format!("wrote at least {:.1} GB in one run", b as f64 / GB)),
            kept.map(|b| format!("its build folder keeps {:.1} GB on this Mac", b as f64 / GB)),
            processor.map(|s| format!("used {:.0} minutes of processor time in one run", s / 60.0)),
            saved.map(|s| format!("would finish {s:.0} seconds sooner on GitHub")),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}
