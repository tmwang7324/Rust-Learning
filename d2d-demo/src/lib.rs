//! A small, deterministic direct-to-device (D2D) satellite simulation for learning Rust.

pub mod core_network;
pub mod error;
pub mod geo;
pub mod ground;
pub mod ids;
pub mod messages;
pub mod network;
pub mod orbit;
pub mod phone;
pub mod radio;
pub mod satellite;
pub mod scenario;
pub mod services;

/// Helpers shared by the unit tests of several modules (compiled only for `cargo test`).
#[cfg(test)]
pub(crate) mod test_util {
    use crate::geo::GeoPoint;
    use crate::ids::{CellId, SatId};
    use crate::messages::Payload;
    use crate::orbit::{CircularOrbit, Ephemeris};
    use crate::radio::LinkReport;

    /// Asserts `a` and `b` differ by at most `tol`, printing both values when they do not.
    #[track_caller]
    pub fn assert_close(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol, "{a} is not within {tol} of {b}");
    }

    /// Centre of the scenario's cell-1 ("Kansas-West").
    pub const CELL_1: GeoPoint = GeoPoint::new(38.9, -100.5);

    /// LEO-1 as the NOC predicts it: overhead cell-1 at t = 60 s (SPEC section 8).
    pub fn leo_1() -> Ephemeris {
        Ephemeris {
            sat: SatId(1),
            orbit: CircularOrbit::passing_over(550_000.0, 53.0, CELL_1, 60.0).unwrap(),
        }
    }

    /// LEO-2 as the NOC predicts it: overhead (38.9, -102.5) at t = 420 s.
    pub fn leo_2() -> Ephemeris {
        Ephemeris {
            sat: SatId(2),
            orbit: CircularOrbit::passing_over(550_000.0, 53.0, GeoPoint::new(38.9, -102.5), 420.0)
                .unwrap(),
        }
    }

    /// A plain SMS to "mum" with the given body.
    pub fn sms(body: &str) -> Payload {
        Payload::Sms {
            to: "mum".into(),
            body: body.into(),
        }
    }

    /// A plausible link report on cell-1 via satellite `sat` with the given SNR; tests that care
    /// about other fields override them with `..sample_link(..)`.
    pub fn sample_link(sat: u8, snr_db: f64) -> LinkReport {
        LinkReport {
            sat: SatId(sat),
            beam_id: 0,
            cell: CellId(1),
            elevation_deg: 60.0,
            slant_range_m: 600_000.0,
            snr_db,
            doppler_hz: 0.0,
            doppler_residual_hz: 0.0,
            timing_residual_s: 0.0,
            service_delay_s: 0.002,
            feeder_delay_s: 0.002,
        }
    }
}
