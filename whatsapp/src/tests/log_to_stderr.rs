use log::{Level, Log, Metadata, Record};

use crate::log_to_stderr::StderrLog;

#[test]
fn only_warnings_and_errors_are_logged() {
    let logs = |level| StderrLog.enabled(&Metadata::builder().level(level).build());
    assert_eq!([Level::Error, Level::Warn, Level::Info].map(logs), [true, true, false]);
    for level in [Level::Warn, Level::Info] {
        StderrLog.log(&Record::builder().level(level).target("test").args(format_args!("a test's line")).build());
    }
    StderrLog.flush();
}
