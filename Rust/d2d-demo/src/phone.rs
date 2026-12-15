//! The phone: picks a satellite from broadcast ephemerides and prepares uplink bursts.

use crate::core_network::toy_auth;
use crate::error::LinkError;
use crate::geo::GeoPoint;
use crate::ids::Imsi;
use crate::messages::{Payload, UplinkBurst};
use crate::orbit::Ephemeris;
use crate::radio::{
    MIN_ELEVATION_DEG, PHONE_EIRP_DBW, RadioPath, doppler_hz, geometry, one_way_delay_s,
};
use std::fmt;

/// A handset with a SIM, a position and (optionally) trees overhead.
#[derive(Clone)]
pub struct Phone {
    /// Human-readable name. Public because the scenario looks phones up by name and the value is
    /// plain data that cannot break any invariant.
    pub name: &'static str,
    imsi: Imsi,
    sim_key: u64,
    location: GeoPoint,
    obstruction_db: f64,
    eirp_dbw: f64,
}

/// Hand-written so the SIM key never ends up in logs or panic messages (derive would print it).
impl fmt::Debug for Phone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Phone")
            .field("name", &self.name)
            .field("imsi", &self.imsi)
            .field("sim_key", &"<hidden>")
            .field("location", &self.location)
            .field("obstruction_db", &self.obstruction_db)
            .field("eirp_dbw", &self.eirp_dbw)
            .finish()
    }
}

impl Phone {
    /// Creates a phone in the open (no obstruction) transmitting at `PHONE_EIRP_DBW`.
    pub fn new(name: &'static str, imsi: Imsi, sim_key: u64, location: GeoPoint) -> Self {
        Self {
            name,
            imsi,
            sim_key,
            location,
            obstruction_db: 0.0,
            eirp_dbw: PHONE_EIRP_DBW,
        }
    }

    /// Consuming builder: the same phone, now under foliage that costs `obstruction_db`.
    pub fn under_trees(mut self, obstruction_db: f64) -> Self {
        self.obstruction_db = obstruction_db;
        self
    }

    /// The SIM's subscriber identity.
    pub fn imsi(&self) -> Imsi {
        self.imsi
    }

    /// Where the phone is (it knows this from GNSS).
    pub fn location(&self) -> GeoPoint {
        self.location
    }

    /// Physical truth for the radio: the position and the obstruction. Only physics reads this.
    pub fn radio_path(&self) -> RadioPath {
        RadioPath {
            phone_position: self.location.to_ecef(),
            obstruction_db: self.obstruction_db,
        }
    }

    /// Picks the ephemeris with the highest PREDICTED elevation, which must reach
    /// `MIN_ELEVATION_DEG`; otherwise no satellite is usable. The returned reference borrows from
    /// `ephemerides`, not from `self`, hence the explicit lifetime.
    pub fn select_satellite<'a>(
        &self,
        t_s: f64,
        ephemerides: &'a [Ephemeris],
    ) -> Result<&'a Ephemeris, LinkError> {
        let ground = self.location.to_ecef();
        ephemerides
            .iter()
            .map(|eph| {
                (
                    eph,
                    geometry(ground, &eph.orbit.state_at(t_s)).elevation_deg,
                )
            })
            .filter(|(_, elevation_deg)| *elevation_deg >= MIN_ELEVATION_DEG)
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(eph, _)| eph)
            .ok_or(LinkError::NoSatelliteInView {
                min_elevation_deg: MIN_ELEVATION_DEG,
            })
    }

    /// Builds a burst the way a real UE would: timing advance = round trip to the PREDICTED
    /// satellite position, frequency offset = minus the predicted Doppler. Only the ephemeris and
    /// the phone's own position are used, never the satellite's true state.
    pub fn prepare_burst(&self, t_s: f64, eph: &Ephemeris, payload: Payload) -> UplinkBurst {
        let g = geometry(self.location.to_ecef(), &eph.orbit.state_at(t_s));
        UplinkBurst {
            imsi: self.imsi,
            payload,
            timing_advance_s: 2.0 * one_way_delay_s(g.slant_range_m),
            freq_offset_hz: -doppler_hz(g.range_rate_m_s),
            eirp_dbw: self.eirp_dbw,
        }
    }

    /// Answers the network's challenge with the SIM key (toy auth, NOT real cryptography).
    pub fn answer_challenge(&self, rand: u64) -> u64 {
        toy_auth(self.sim_key, rand)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::SPEED_OF_LIGHT_M_S;
    use crate::ids::SatId;
    use crate::test_util::{CELL_1, assert_close, leo_1, leo_2};

    fn phone_at(location: GeoPoint) -> Phone {
        Phone::new("p", Imsi::new(1).unwrap(), 42, location)
    }

    #[test]
    fn lisbon_sees_no_satellite() {
        let lisbon = phone_at(GeoPoint::new(38.72, -9.14));
        let ephs = [leo_1(), leo_2()];
        let err = lisbon.select_satellite(140.0, &ephs).unwrap_err();
        assert!(matches!(err, LinkError::NoSatelliteInView { .. }));
    }

    #[test]
    fn selects_the_highest_satellite() {
        let ephs = [leo_1(), leo_2()];
        let farm = phone_at(GeoPoint::new(38.95, -100.45));
        assert_eq!(farm.select_satellite(20.0, &ephs).unwrap().sat, SatId(1));
        assert_eq!(farm.select_satellite(420.0, &ephs).unwrap().sat, SatId(2));
    }

    #[test]
    fn gap_between_passes_means_no_satellite() {
        let ephs = [leo_1(), leo_2()];
        let farm = phone_at(GeoPoint::new(38.95, -100.45));
        assert!(farm.select_satellite(240.0, &ephs).is_err());
    }

    #[test]
    fn timing_advance_matches_the_true_round_trip_within_a_microsecond() {
        // Truth is 150 m further along the track than the prediction.
        let eph = leo_1();
        let truth = eph.orbit.with_along_track_error(150.0);
        let farm = phone_at(GeoPoint::new(38.95, -100.45));
        let burst = farm.prepare_burst(20.0, &eph, Payload::AttachRequest);
        let true_range = geometry(farm.radio_path().phone_position, &truth.state_at(20.0));
        let true_round_trip_s = 2.0 * true_range.slant_range_m / SPEED_OF_LIGHT_M_S;
        assert_close(burst.timing_advance_s, true_round_trip_s, 1e-6);
        assert_eq!(burst.imsi, farm.imsi());
        assert_eq!(burst.eirp_dbw, PHONE_EIRP_DBW);
    }

    #[test]
    fn frequency_offset_cancels_the_predicted_doppler() {
        let eph = leo_1();
        let farm = phone_at(GeoPoint::new(38.95, -100.45));
        let burst = farm.prepare_burst(20.0, &eph, Payload::AttachRequest);
        let g = geometry(farm.radio_path().phone_position, &eph.orbit.state_at(20.0));
        assert_close(
            burst.freq_offset_hz + doppler_hz(g.range_rate_m_s),
            0.0,
            1e-9,
        );
        // Approaching satellite: positive Doppler, so the phone shifts down.
        assert!(burst.freq_offset_hz < -20_000.0);
    }

    #[test]
    fn debug_output_hides_the_sim_key() {
        let p = Phone::new("p", Imsi::new(1).unwrap(), 0xDEAD_BEEF, CELL_1);
        let text = format!("{p:?}");
        assert!(text.contains("<hidden>"));
        assert!(!text.contains("3735928559"), "{text}");
    }

    #[test]
    fn under_trees_sets_the_obstruction() {
        let cabin = phone_at(CELL_1).under_trees(16.0);
        assert_eq!(cabin.radio_path().obstruction_db, 16.0);
        assert_eq!(phone_at(CELL_1).radio_path().obstruction_db, 0.0);
    }

    #[test]
    fn answer_challenge_is_deterministic_and_depends_on_rand() {
        let p = phone_at(CELL_1);
        assert_eq!(p.answer_challenge(7), p.answer_challenge(7));
        assert_ne!(p.answer_challenge(7), p.answer_challenge(8));
        // Same function as the core's: the phone's SIM key is 42 in `phone_at`.
        assert_eq!(p.answer_challenge(7), toy_auth(42, 7));
    }
}
