//! Scenario outcomes and the JSONL report.
//!
//! A scenario ends in one of four states, and the distinction matters:
//! `pass` means the check ran and held; `fail` means it ran and did not;
//! `blocked` means a prerequisite is missing (e.g. an RPC that another
//! issue still owns); `pending` means the evidence is not available yet
//! (e.g. a 24-hour receipt has not aged, or staging metrics were not
//! supplied). `skipped` is for runs with no endpoint configured at all.
//! Only `fail` turns the test red: a blocked or pending scenario is an
//! honest record, not a false pass and not a false alarm.

use std::io::Write as _;

use serde_json::json;

use crate::config;

/// The non-pass outcome of a scenario.
pub enum Outcome {
    /// The check ran and did not hold.
    Failed(String),
    /// A prerequisite is missing; the check could not run.
    Blocked(String),
    /// The evidence is not available yet; the check could not run.
    Pending(String),
}

/// Append one JSON line to the report file and print the one-line log
/// form. Never fails the test: a report write error is printed and the
/// scenario's own outcome stands.
pub fn record(scenario: &str, status: &str, detail: &str) {
    println!("STAGING_RESULT {scenario} {status} {detail}");
    let line = json!({
        "scenario": scenario,
        "status": status,
        "detail": detail,
        "timestamp_ms": config::now_ms(),
    });
    let path = config::Config::from_env()
        .map(|c| c.report_path)
        .unwrap_or_else(|| "target/staging-report.jsonl".into());
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        let _ = std::fs::create_dir_all(parent);
    }
    match std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        Ok(mut file) => {
            let _ = writeln!(file, "{line}");
        }
        Err(error) => {
            eprintln!("STAGING_RESULT {scenario} report-write-failed: {error}");
        }
    }
}
