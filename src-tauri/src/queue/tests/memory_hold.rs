//! When memory is short enough to hold new workers back.

use super::*;

fn at(level: u32, percent_free: u32) -> MemoryReading {
    MemoryReading { level, percent_free }
}

#[test]
fn critical_pressure_always_holds_workers_and_normal_never_does() {
    for held in [false, true] {
        for percent_free in [0, 14, 15, 24, 25, 100] {
            assert!(holds_workers(at(4, percent_free), held));
            assert!(!holds_workers(at(1, percent_free), held));
        }
    }
}

#[test]
fn a_mac_that_sits_at_warning_starts_workers() {
    // What an 8 GB Mac had free while at warning, over an hour.
    for percent_free in 28..=46 {
        assert!(!holds_workers(at(2, percent_free), false));
        assert!(!holds_workers(at(2, percent_free), true));
    }
}

#[test]
fn at_warning_the_hold_starts_low_and_ends_higher() {
    let readings = [15, 14, 15, 24, 14, 25, 24, 15, 14];
    let mut held = false;
    let held_after_each: Vec<bool> = readings.iter().map(|&percent_free| { held = holds_workers(at(2, percent_free), held); held }).collect();
    assert_eq!(held_after_each, [false, true, true, true, true, false, false, false, true]);
}

#[test]
fn a_hold_from_critical_pressure_lasts_until_enough_memory_is_free() {
    assert!(holds_workers(at(2, 24), true));
    assert!(!holds_workers(at(2, 25), true));
    assert!(!holds_workers(at(1, 10), true));
}

#[cfg(target_os = "macos")]
#[test]
fn macos_gives_its_pressure_level_and_percent_free() {
    assert!([1, 2, 4].contains(&read_system_number(c"kern.memorystatus_vm_pressure_level").unwrap()));
    assert!((0..=100).contains(&read_system_number(c"kern.memorystatus_level").unwrap()));
    assert_eq!(read_system_number(c"kern.no_such_name"), None);
}
