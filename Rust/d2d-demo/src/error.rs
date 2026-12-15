//! Error types for the library. Each layer has its own `thiserror` enum.

use crate::ids::{Imsi, SatId};
use crate::services::{ServiceError, ServiceKind};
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

/// Why a radio link between phone, satellite and gateway did not work.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum LinkError {
    /// No satellite is high enough in the sky for the phone to use.
    #[error("no satellite above {min_elevation_deg}° in view")]
    NoSatelliteInView {
        /// The elevation threshold that no satellite reached, degrees.
        min_elevation_deg: f64,
    },
    /// The phone is outside every beam the satellite has switched on.
    #[error("{sat}: phone is not inside any active beam")]
    NotInBeam {
        /// The satellite that was asked to relay.
        sat: SatId,
    },
    /// The signal is too weak for even the most robust service (text).
    #[error("SNR {snr_db:.1} dB below {required_db:.1} dB")]
    SnrTooLow {
        /// Received SNR in dB.
        snr_db: f64,
        /// Minimum SNR in dB.
        required_db: f64,
    },
    /// The burst arrived so far off in time that it spills out of the cyclic prefix.
    #[error("timing error {residual_us:.2} µs exceeds cyclic prefix {limit_us:.2} µs")]
    TimingOutsideCp {
        /// Absolute timing error in microseconds.
        residual_us: f64,
        /// Cyclic prefix length in microseconds.
        limit_us: f64,
    },
    /// The carrier is off by more than the receiver can tolerate.
    #[error("frequency error {residual_hz:.0} Hz exceeds {limit_hz:.0} Hz")]
    DopplerResidual {
        /// Absolute frequency error in Hz.
        residual_hz: f64,
        /// Maximum tolerated error in Hz.
        limit_hz: f64,
    },
    /// The satellite is too low for the gateway to reach it.
    #[error("feeder link to {sat} down (elevation {elevation_deg:.1}°)")]
    FeederLinkDown {
        /// The satellite the gateway tried to reach.
        sat: SatId,
        /// Elevation of the satellite at the gateway, degrees.
        elevation_deg: f64,
    },
}

/// Why the core network refused a request.
///
/// No `Clone` or `PartialEq`: the `Service` variant holds a `Box<dyn Error>`, which has neither.
#[derive(Debug, Error)]
pub enum CoreError {
    /// The IMSI is not provisioned in the core.
    #[error("unknown subscriber {0}")]
    UnknownSubscriber(Imsi),
    /// The service needs registration and the subscriber has not completed authentication.
    #[error("subscriber {0} is not registered")]
    NotRegistered(Imsi),
    /// An authentication response arrived without a challenge being outstanding.
    #[error("no pending challenge for {0}")]
    NoPendingChallenge(Imsi),
    /// The response did not match what the core computed.
    #[error("authentication failed for {0}")]
    AuthFailed(Imsi),
    /// No service is registered for this kind of payload.
    #[error("no {0:?} service")]
    NoService(ServiceKind),
    /// The service ran and refused. The message does not repeat the source's text: `{:#}`
    /// prints the whole chain, so repeating it would show it twice.
    #[error("{kind:?} service refused the request")]
    Service {
        /// Which service refused.
        kind: ServiceKind,
        /// The service's own error, boxed; downcast it to get the concrete type back.
        #[source]
        source: ServiceError,
    },
}
