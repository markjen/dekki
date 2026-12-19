//! HTTP service library and dekki-server binary.

pub mod account;
pub mod accounts;
pub mod flow;
pub mod history;
pub mod http;
pub mod jwks_refresh;
pub mod logging;
pub mod machine;
pub mod safety;
pub mod service;
pub mod storage;
pub mod timer_gcp;

pub use machine::{SessionState, TableCommand, TableError, TableEvent, TableMachine};
pub use service::{ComputerMoveScheduler, Service, ServiceError};

/// Returns the crate identifier for smoke verification.
///
/// ```
/// assert_eq!(dekki_service::crate_name(), "dekki-service");
/// ```
#[must_use]
pub const fn crate_name() -> &'static str {
    "dekki-service"
}

#[cfg(test)]
mod tests {
    use super::crate_name;

    #[test]
    fn placeholder_smoke() {
        assert_eq!(crate_name(), "dekki-service");
    }
}
