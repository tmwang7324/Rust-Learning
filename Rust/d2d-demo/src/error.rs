//! Error types for the library. Each layer has its own `thiserror` enum.

use thiserror::Error;

/// A problem with how the simulation was configured (bad numbers handed to a constructor).
#[derive(Debug, Clone, PartialEq, Error)]
pub enum ConfigError {
    /// An IMSI must fit in 15 decimal digits.
    #[error("IMSI {0} has more than 15 digits")]
    InvalidImsi(u64),
}
