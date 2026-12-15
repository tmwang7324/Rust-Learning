//! Error types for the library. Each layer has its own `thiserror` enum.

use thiserror::Error;

/// A problem with how the simulation was configured (bad numbers handed to a constructor).
#[derive(Debug, Clone, PartialEq, Error)]
pub enum ConfigError {
    /// An orbit needs a positive altitude above the surface.
    #[error("altitude must be positive, got {altitude_m} m")]
    InvalidAltitude {
        /// The rejected altitude in metres.
        altitude_m: f64,
    },
    /// A satellite never gets above latitude `inclination` (non-rotating Earth, circular orbit).
    #[error("latitude {lat_deg}° is not reachable with inclination {inclination_deg}°")]
    LatitudeNotReachable {
        /// The requested latitude in degrees.
        lat_deg: f64,
        /// The orbit inclination in degrees.
        inclination_deg: f64,
    },
    /// An IMSI must fit in 15 decimal digits.
    #[error("IMSI {0} has more than 15 digits")]
    InvalidImsi(u64),
}
