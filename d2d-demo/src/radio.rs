//! Radio physics: geometry, Doppler, path loss, noise and SNR, plus the link report.

use crate::geo::{SPEED_OF_LIGHT_M_S, Vec3, elevation_deg};
use crate::ids::{CellId, SatId};
use crate::orbit::StateVector;
use std::fmt;

/// Uplink carrier frequency (LTE band 25 / PCS) in Hz.
pub const CARRIER_HZ: f64 = 1.9e9;
/// Uplink bandwidth in Hz (6 resource blocks of 180 kHz).
pub const UL_BANDWIDTH_HZ: f64 = 1.08e6;
/// Boltzmann's constant as 10*log10(k) in dBW per K per Hz.
pub const BOLTZMANN_DBW_PER_K_HZ: f64 = -228.6;
/// Satellite receiver noise temperature in kelvin (illustrative).
pub const SAT_NOISE_TEMP_K: f64 = 500.0;
/// Polarization and atmosphere losses in dB (illustrative).
pub const MISC_LOSS_DB: f64 = 2.0;
/// Phone transmit power (23 dBm, 0 dBi antenna) in dBW.
pub const PHONE_EIRP_DBW: f64 = -7.0;
/// Lowest elevation at which a phone may use a satellite, in degrees (illustrative).
pub const MIN_ELEVATION_DEG: f64 = 25.0;
/// Lowest elevation at which the gateway can talk to a satellite, in degrees (illustrative).
pub const FEEDER_MIN_ELEVATION_DEG: f64 = 10.0;
/// Cyclic prefix length in seconds (LTE/NR normal CP at 15 kHz spacing).
pub const CYCLIC_PREFIX_S: f64 = 4.69e-6;
/// Largest uplink frequency error the receiver tolerates, in Hz (illustrative).
pub const MAX_FREQ_ERROR_HZ: f64 = 1_500.0;
/// Minimum SNR for text services in dB (illustrative).
pub const MIN_SNR_TEXT_DB: f64 = -6.0;
/// Minimum SNR for voice in dB (illustrative).
pub const MIN_SNR_VOICE_DB: f64 = 3.0;

/// Where a satellite is as seen from a fixed point on the ground.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Geometry {
    /// Straight-line distance in metres.
    pub slant_range_m: f64,
    /// Elevation above the local horizon in degrees.
    pub elevation_deg: f64,
    /// Rate of change of the distance in m/s (positive = moving away).
    pub range_rate_m_s: f64,
}

/// Slant range, elevation and range rate of `sat` as seen from the static point `ground`.
///
/// range_rate = (sat.pos - ground) . sat.vel / |sat.pos - ground|; the ground velocity is zero
/// because the Earth does not rotate in this model.
/// The caller guarantees `ground != sat.position`: the slant range is a divisor.
pub fn geometry(ground: Vec3, sat: &StateVector) -> Geometry {
    let line_of_sight = sat.position - ground;
    let slant_range_m = line_of_sight.norm();
    Geometry {
        slant_range_m,
        elevation_deg: elevation_deg(ground, sat.position),
        range_rate_m_s: line_of_sight.dot(sat.velocity) / slant_range_m,
    }
}

/// Doppler shift the receiver sees, in Hz: negative while the distance grows.
pub fn doppler_hz(range_rate_m_s: f64) -> f64 {
    -range_rate_m_s / SPEED_OF_LIGHT_M_S * CARRIER_HZ
}

/// Free-space path loss in dB: 20 log10(4 pi d f / c).
pub fn fspl_db(distance_m: f64) -> f64 {
    20.0 * (4.0 * std::f64::consts::PI * distance_m * CARRIER_HZ / SPEED_OF_LIGHT_M_S).log10()
}

/// Thermal noise power in dBW for a receiver at `temp_k` over `bandwidth_hz`.
pub fn noise_dbw(temp_k: f64, bandwidth_hz: f64) -> f64 {
    BOLTZMANN_DBW_PER_K_HZ + 10.0 * temp_k.log10() + 10.0 * bandwidth_hz.log10()
}

/// Time for a radio signal to cover `distance_m`, in seconds.
pub fn one_way_delay_s(distance_m: f64) -> f64 {
    distance_m / SPEED_OF_LIGHT_M_S
}

/// Uplink SNR in dB: eirp - path loss + receive gain - losses - noise.
pub fn uplink_snr_db(eirp_dbw: f64, distance_m: f64, rx_gain_dbi: f64, losses_db: f64) -> f64 {
    eirp_dbw - fspl_db(distance_m) + rx_gain_dbi
        - losses_db
        - noise_dbw(SAT_NOISE_TEMP_K, UL_BANDWIDTH_HZ)
}

/// Physical truth about where the phone is. The network never reads this except through physics.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RadioPath {
    /// True phone position on the Earth's surface.
    pub phone_position: Vec3,
    /// Extra loss from trees, walls and so on, in dB.
    pub obstruction_db: f64,
}

/// What the network learned about one uplink: the physical quality of the link.
#[derive(Debug, Clone, PartialEq)]
pub struct LinkReport {
    /// Satellite that received the burst.
    pub sat: SatId,
    /// Beam that covered the phone.
    pub beam_id: u8,
    /// Cell that beam was serving.
    pub cell: CellId,
    /// Elevation of the satellite at the phone, degrees.
    pub elevation_deg: f64,
    /// Phone-to-satellite distance in metres.
    pub slant_range_m: f64,
    /// Received signal-to-noise ratio in dB.
    pub snr_db: f64,
    /// Doppler shift without any pre-compensation, Hz.
    pub doppler_hz: f64,
    /// Doppler error left after the phone's pre-compensation, Hz.
    pub doppler_residual_hz: f64,
    /// Round-trip delay minus the phone's timing advance: 2 d_true / c - TA, seconds.
    pub timing_residual_s: f64,
    /// One-way phone-to-satellite delay in seconds.
    pub service_delay_s: f64,
    /// One-way satellite-to-gateway delay in seconds (filled in by the gateway).
    pub feeder_delay_s: f64,
}

impl fmt::Display for LinkReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} beam {} {} | el {:.1}° {:.0} km | SNR {:.1} dB | \
             Doppler {:+.2} kHz (resid {:.1} Hz) | TA err {:.2} µs | delay {:.2}+{:.2} ms",
            self.sat,
            self.beam_id,
            self.cell,
            self.elevation_deg,
            self.slant_range_m / 1e3,
            self.snr_db,
            self.doppler_hz / 1e3,
            self.doppler_residual_hz,
            // The sign is not interesting in a one-line summary.
            self.timing_residual_s.abs() * 1e6,
            self.service_delay_s * 1e3,
            self.feeder_delay_s * 1e3,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::EARTH_RADIUS_M;
    use crate::test_util::assert_close;

    const ALT_M: f64 = 550_000.0;

    /// Ground point on +x and a satellite straight above it, flying along +y.
    fn zenith() -> (Vec3, StateVector) {
        let ground = Vec3::new(EARTH_RADIUS_M, 0.0, 0.0);
        let sat = StateVector {
            position: Vec3::new(EARTH_RADIUS_M + ALT_M, 0.0, 0.0),
            velocity: Vec3::new(0.0, 7_589.0, 0.0),
        };
        (ground, sat)
    }

    #[test]
    fn fspl_at_550_km() {
        assert_close(fspl_db(550_000.0), 152.83, 0.01);
    }

    #[test]
    fn noise_of_500_k_over_1_08_mhz() {
        assert_close(noise_dbw(SAT_NOISE_TEMP_K, UL_BANDWIDTH_HZ), -141.28, 0.01);
    }

    #[test]
    fn zenith_snr_is_15_45_db() {
        assert_close(
            uplink_snr_db(PHONE_EIRP_DBW, ALT_M, 36.0, MISC_LOSS_DB),
            15.45,
            0.05,
        );
    }

    #[test]
    fn zenith_geometry_has_zero_range_rate() {
        let (ground, sat) = zenith();
        let g = geometry(ground, &sat);
        assert_close(g.slant_range_m, ALT_M, 1e-6);
        assert_close(g.elevation_deg, 90.0, 1e-9);
        assert_close(g.range_rate_m_s, 0.0, 1e-9);
    }

    #[test]
    fn receding_satellite_gives_negative_doppler() {
        let (ground, mut sat) = zenith();
        // The satellite flies along +y. Once it is at y > 0 it has passed the ground point, so it
        // is moving away from it.
        sat.position = Vec3::new(EARTH_RADIUS_M + ALT_M, 1_000_000.0, 0.0);
        let g = geometry(ground, &sat);
        assert!(g.range_rate_m_s > 0.0);
        assert!(doppler_hz(g.range_rate_m_s) < 0.0);
        // At y < 0 it is still approaching, which gives the opposite sign.
        sat.position.y = -1_000_000.0;
        let g = geometry(ground, &sat);
        assert!(doppler_hz(g.range_rate_m_s) > 0.0);
    }

    #[test]
    fn doppler_magnitude_matches_formula() {
        // 1 km/s of closing speed at 1.9 GHz is about 6.34 kHz.
        assert_close(
            doppler_hz(-1_000.0),
            1_000.0 / SPEED_OF_LIGHT_M_S * CARRIER_HZ,
            1e-9,
        );
    }

    #[test]
    fn one_way_delay_at_zenith() {
        assert_close(one_way_delay_s(ALT_M), 1.835e-3, 1e-6);
    }

    #[test]
    fn link_report_display_matches_spec_format() {
        let report = LinkReport {
            sat: SatId(1),
            beam_id: 0,
            cell: CellId(1),
            elevation_deg: 81.4,
            slant_range_m: 556_000.0,
            snr_db: 14.6,
            doppler_hz: 6_630.0,
            doppler_residual_hz: 11.7,
            timing_residual_s: 0.14e-6,
            service_delay_s: 1.85e-3,
            feeder_delay_s: 2.02e-3,
        };
        assert_eq!(
            report.to_string(),
            "LEO-1 beam 0 cell-1 | el 81.4° 556 km | SNR 14.6 dB | \
             Doppler +6.63 kHz (resid 11.7 Hz) | TA err 0.14 µs | delay 1.85+2.02 ms"
        );
    }
}
