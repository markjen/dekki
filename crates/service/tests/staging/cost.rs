//! Cost measurement for #118: dollars per 1,000 hands and per idle
//! table-hour, measured against staging and compared with the
//! `docs/architecture.md` estimate.
//!
//! The math here is pure and unit-tested with synthetic inputs (the tests
//! are labelled synthetic). Nothing in this module invents a staging
//! number: the measured inputs — Firestore read/write deltas and Cloud
//! Run billable instance time — arrive in the metrics file the scheduled
//! workflow builds from Cloud Monitoring around the run. Without that
//! file the scenario records `pending`.
//!
//! Rates are the list prices linked from `docs/architecture.md`, recorded
//! with the date they were taken so a later run can re-derive the result
//! at current prices. The architecture estimate this compares against is
//! 1.8M polls and 90,000 writes per 1,000 fifteen-minute hands with four
//! foreground clients — Firestore only, before backoff.

use serde::Deserialize;

/// List prices used for the conversion, with their source date. Override
/// them in the metrics file when the list price moves; the report always
/// records the rates it used.
#[derive(Clone, Copy, Debug)]
pub struct CostRates {
    /// Firestore document reads, USD per 100,000.
    pub firestore_read_usd_per_100k: f64,
    /// Firestore document writes, USD per 100,000.
    pub firestore_write_usd_per_100k: f64,
    /// Cloud Run vCPU, USD per vCPU-second.
    pub run_vcpu_usd_per_second: f64,
    /// Cloud Run memory, USD per GiB-second.
    pub run_memory_usd_per_gib_second: f64,
    /// Date the rates were taken from the pricing pages.
    pub as_of: &'static str,
}

impl Default for CostRates {
    fn default() -> Self {
        Self {
            firestore_read_usd_per_100k: 0.06,
            firestore_write_usd_per_100k: 0.18,
            run_vcpu_usd_per_second: 0.000_024,
            run_memory_usd_per_gib_second: 0.000_002_5,
            as_of: "2026-11-30",
        }
    }
}

/// The architecture's example workload, for the comparison column.
pub const ESTIMATE_POLLS_PER_1000_HANDS: f64 = 1_800_000.0;
/// Thirty commands per hand, each with a head, receipt and event-batch
/// write.
pub const ESTIMATE_WRITES_PER_1000_HANDS: f64 = 90_000.0;
/// Commands in one hand, per the architecture estimate.
pub const COMMANDS_PER_HAND: f64 = 30.0;

/// Measured usage for one run, from the client-side workload plus the
/// Cloud Monitoring deltas the workflow records around it.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub struct Usage {
    /// ApplyCommand calls that committed in the workload.
    #[serde(default)]
    pub commands: u64,
    /// Snapshot polls (GetSession/ReadEvents) in the workload.
    #[serde(default)]
    pub polls: u64,
    /// Wall-clock seconds the workload ran.
    #[serde(default)]
    pub elapsed_secs: f64,
    /// Firestore document reads in the window (Monitoring delta).
    #[serde(default)]
    pub firestore_reads: u64,
    /// Firestore document writes in the window (Monitoring delta).
    #[serde(default)]
    pub firestore_writes: u64,
    /// Cloud Run billable instance-seconds in the window.
    #[serde(default)]
    pub run_billable_instance_seconds: f64,
    /// vCPUs of the deployed service revision.
    #[serde(default = "default_vcpu")]
    pub run_vcpu: f64,
    /// Memory GiB of the deployed service revision.
    #[serde(default = "default_memory_gib")]
    pub run_memory_gib: f64,
}

fn default_vcpu() -> f64 {
    1.0
}

fn default_memory_gib() -> f64 {
    0.5
}

/// The cost report: measured dollars, and the architecture estimate for
/// the same 1,000 hands (Firestore only).
#[derive(Clone, Debug)]
pub struct CostReport {
    /// Measured dollars per 1,000 completed hands, or `None` when the
    /// workload committed no hand's worth of commands.
    pub cost_per_1000_hands_usd: Option<f64>,
    /// Measured dollars for one idle table-hour, extrapolated linearly
    /// from the idle poll window and labelled as such.
    pub cost_per_idle_table_hour_usd: f64,
    /// The architecture estimate per 1,000 hands (Firestore only).
    pub estimate_per_1000_hands_usd: f64,
    /// Hands the measured workload represents.
    pub hands_measured: f64,
    /// Rates the conversion used.
    pub rates: CostRates,
}

fn window_cost(usage: &Usage, rates: &CostRates) -> f64 {
    let reads = usage.firestore_reads as f64 / 100_000.0 * rates.firestore_read_usd_per_100k;
    let writes = usage.firestore_writes as f64 / 100_000.0 * rates.firestore_write_usd_per_100k;
    let per_instance_second = rates.run_vcpu_usd_per_second * usage.run_vcpu
        + rates.run_memory_usd_per_gib_second * usage.run_memory_gib;
    reads + writes + usage.run_billable_instance_seconds * per_instance_second
}

/// Convert measured usage into the #118 cost numbers. The idle-hour
/// figure extrapolates the measured idle window linearly; the report
/// labels it extrapolated and records the window length.
#[must_use]
pub fn estimate(usage: &Usage, rates: &CostRates) -> CostReport {
    let cost = window_cost(usage, rates);
    let hands = usage.commands as f64 / COMMANDS_PER_HAND;
    let cost_per_1000_hands_usd = if hands > 0.0 {
        Some(cost / hands * 1_000.0)
    } else {
        None
    };
    let idle_per_hour = if usage.elapsed_secs > 0.0 {
        cost / usage.elapsed_secs * 3_600.0
    } else {
        0.0
    };
    let estimate = ESTIMATE_POLLS_PER_1000_HANDS / 100_000.0 * rates.firestore_read_usd_per_100k
        + ESTIMATE_WRITES_PER_1000_HANDS / 100_000.0 * rates.firestore_write_usd_per_100k;
    CostReport {
        cost_per_1000_hands_usd,
        cost_per_idle_table_hour_usd: idle_per_hour,
        estimate_per_1000_hands_usd: estimate,
        hands_measured: hands,
        rates: *rates,
    }
}

/// The metrics file the workflow writes: Monitoring deltas plus the
/// deployed revision's shape. Missing fields default to zero so a
/// partial file still produces a report that says what it lacked.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct MetricsFile {
    #[serde(default)]
    pub usage: Usage,
    #[serde(default)]
    pub firestore_read_usd_per_100k: Option<f64>,
    #[serde(default)]
    pub firestore_write_usd_per_100k: Option<f64>,
    #[serde(default)]
    pub run_vcpu_usd_per_second: Option<f64>,
    #[serde(default)]
    pub run_memory_usd_per_gib_second: Option<f64>,
}

impl MetricsFile {
    #[must_use]
    pub fn rates(&self) -> CostRates {
        let mut rates = CostRates::default();
        if let Some(v) = self.firestore_read_usd_per_100k {
            rates.firestore_read_usd_per_100k = v;
        }
        if let Some(v) = self.firestore_write_usd_per_100k {
            rates.firestore_write_usd_per_100k = v;
        }
        if let Some(v) = self.run_vcpu_usd_per_second {
            rates.run_vcpu_usd_per_second = v;
        }
        if let Some(v) = self.run_memory_usd_per_gib_second {
            rates.run_memory_usd_per_gib_second = v;
        }
        rates
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Synthetic inputs only: these pin the arithmetic, not a staging
    /// measurement. No number here is a staging result.
    #[test]
    fn synthetic_workload_converts_to_per_hand_costs() {
        let usage = Usage {
            commands: 30,
            polls: 100,
            elapsed_secs: 60.0,
            firestore_reads: 1_800,
            firestore_writes: 90,
            run_billable_instance_seconds: 60.0,
            run_vcpu: 1.0,
            run_memory_gib: 0.5,
        };
        let report = estimate(&usage, &CostRates::default());
        // One hand measured: 1,800 reads ($0.00108) + 90 writes
        // ($0.000162) + 60 instance-seconds at $0.00002525/s ($0.001515).
        let per_hand = 0.001_08 + 0.000_162 + 60.0 * 0.000_025_25;
        assert!((report.cost_per_1000_hands_usd.unwrap() - per_hand * 1_000.0).abs() < 1e-9);
        assert!((report.cost_per_idle_table_hour_usd - per_hand * 60.0).abs() < 1e-9);
        // Architecture estimate: 1.8M reads + 90k writes, Firestore only.
        assert!((report.estimate_per_1000_hands_usd - 1.242).abs() < 1e-9);
    }

    #[test]
    fn synthetic_no_commands_means_no_per_hand_cost() {
        let usage = Usage {
            elapsed_secs: 60.0,
            ..Usage::default()
        };
        let report = estimate(&usage, &CostRates::default());
        assert!(report.cost_per_1000_hands_usd.is_none());
        assert_eq!(report.cost_per_idle_table_hour_usd, 0.0);
    }
}
