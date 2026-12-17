//! The satellite: a phased array steered by an uploaded plan, and the uplink relay checks.

use crate::error::LinkError;
use crate::geo::{SPEED_OF_LIGHT_M_S, Vec3};
use crate::ground::PlanEntry;
use crate::ids::{CellId, SatId};
use crate::messages::{RelayedFrame, UplinkBurst};
use crate::orbit::{CircularOrbit, StateVector};
use crate::radio::{
    CYCLIC_PREFIX_S, LinkReport, MAX_FREQ_ERROR_HZ, MIN_SNR_TEXT_DB, MISC_LOSS_DB, RadioPath,
    doppler_hz, geometry, one_way_delay_s, uplink_snr_db,
};

/// A flat phased-array antenna that forms steerable beams electronically.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhasedArray {
    /// Gain at the beam centre when pointing straight ahead, dBi.
    pub peak_gain_dbi: f64,
    /// Full width of the main lobe at 3 dB below peak, degrees.
    pub beamwidth_deg: f64,
    /// Largest angle away from the array's normal that a beam can be steered to, degrees.
    pub max_scan_deg: f64,
    /// How fast gain falls as the beam is steered away from the normal (cos^n law).
    pub scan_loss_exponent: f64,
}

impl Default for PhasedArray {
    /// 36 dBi, 3 degree beams, 60 degree scan range, exponent 1.3 (illustrative values).
    fn default() -> Self {
        Self {
            peak_gain_dbi: 36.0,
            beamwidth_deg: 3.0,
            max_scan_deg: 60.0,
            scan_loss_exponent: 1.3,
        }
    }
}

impl PhasedArray {
    /// Gain toward a point `off_axis_deg` from the beam centre when the beam is steered
    /// `scan_deg` from the array normal: peak - 12 (off / beamwidth)^2 + 10 n log10(cos scan).
    /// The parabola is only a good model inside the main lobe, so check `in_beam` first.
    pub fn gain_dbi(&self, off_axis_deg: f64, scan_deg: f64) -> f64 {
        let beam_shape_db = -12.0 * (off_axis_deg / self.beamwidth_deg).powi(2);
        let scan_loss_db = 10.0 * self.scan_loss_exponent * scan_deg.to_radians().cos().log10();
        self.peak_gain_dbi + beam_shape_db + scan_loss_db
    }

    /// True if a point `off_axis_deg` from the beam centre is inside the main lobe (half-width).
    pub fn in_beam(&self, off_axis_deg: f64) -> bool {
        off_axis_deg <= self.beamwidth_deg / 2.0
    }

    /// True if a beam can be steered `scan_deg` away from the array normal.
    pub fn can_scan(&self, scan_deg: f64) -> bool {
        scan_deg <= self.max_scan_deg
    }
}

/// A beam that is switched on right now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActiveBeam {
    /// Beam number on this satellite.
    pub beam_id: u8,
    /// The cell it serves.
    pub cell: CellId,
    /// Unit vector the beam points along.
    pub boresight: Vec3,
    /// Angle between the boresight and straight down (nadir), degrees.
    pub scan_deg: f64,
}

/// A satellite with a true orbit, its own (slightly wrong) idea of that orbit, and a beam plan.
#[derive(Debug, Clone)]
pub struct Satellite {
    id: SatId,
    truth: CircularOrbit,
    onboard_estimate: CircularOrbit,
    array: PhasedArray,
    plan: Vec<PlanEntry>,
}

impl Satellite {
    /// Creates a satellite flying `truth`. Its onboard position estimate is `truth` displaced
    /// by `onboard_error_m` along the track, so beams are pointed from a slightly wrong place.
    pub fn new(id: SatId, truth: CircularOrbit, onboard_error_m: f64, array: PhasedArray) -> Self {
        Self {
            id,
            truth,
            onboard_estimate: truth.with_along_track_error(onboard_error_m),
            array,
            plan: Vec::new(),
        }
    }

    /// This satellite's identifier.
    pub fn id(&self) -> SatId {
        self.id
    }

    /// The true position and velocity at `t_s`.
    pub fn truth_state(&self, t_s: f64) -> StateVector {
        self.truth.state_at(t_s)
    }

    /// Replaces the beam plan. Takes ownership: the NOC hands the plan over, it does not keep it.
    pub fn upload_plan(&mut self, plan: Vec<PlanEntry>) {
        self.plan = plan;
    }

    /// The beam plan currently uploaded (empty before the first upload).
    pub fn plan(&self) -> &[PlanEntry] {
        &self.plan
    }

    /// Beams that the plan switches on at `t_s`.
    ///
    /// Boresight = unit(target - ONBOARD estimate position); scan = angle(boresight, -truth
    /// position), because the array physically hangs on the true satellite. Edition 2024: the
    /// returned iterator captures `&self` without `+ '_`.
    pub fn active_beams(&self, t_s: f64) -> impl Iterator<Item = ActiveBeam> {
        // Positions are `Copy`, so the closures below take their own copy and only `self.plan`
        // stays borrowed.
        let believed_position = self.onboard_estimate.state_at(t_s).position;
        let true_position = self.truth.state_at(t_s).position;
        self.plan
            .iter()
            .filter(move |entry| entry.is_active(t_s))
            .map(move |entry| {
                let boresight = (entry.target.to_ecef() - believed_position).unit();
                ActiveBeam {
                    beam_id: entry.beam_id,
                    cell: entry.cell,
                    boresight,
                    scan_deg: boresight.angle_between_deg(-true_position),
                }
            })
    }

    /// Relays a burst if the link allows it. Checks, in order: in a beam (and scannable), then
    /// SNR >= `MIN_SNR_TEXT_DB`, then |timing residual| <= cyclic prefix, then |Doppler
    /// residual| <= `MAX_FREQ_ERROR_HZ`. Physics uses the TRUTH position, never the estimate.
    pub fn relay_uplink(
        &self,
        t_s: f64,
        path: &RadioPath,
        burst: UplinkBurst,
    ) -> Result<RelayedFrame, LinkError> {
        let state = self.truth.state_at(t_s);
        let to_phone = path.phone_position - state.position;

        // 1. Pick the in-beam, scannable active beam closest to its centre.
        let (beam, off_axis_deg) = self
            .active_beams(t_s)
            .map(|beam| (beam, beam.boresight.angle_between_deg(to_phone)))
            .filter(|(beam, off)| self.array.in_beam(*off) && self.array.can_scan(beam.scan_deg))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .ok_or(LinkError::NotInBeam { sat: self.id })?;

        // 2. Enough SNR for the most robust service?
        let geo = geometry(path.phone_position, &state);
        let gain_dbi = self.array.gain_dbi(off_axis_deg, beam.scan_deg);
        let losses_db = MISC_LOSS_DB + path.obstruction_db;
        let snr_db = uplink_snr_db(burst.eirp_dbw, geo.slant_range_m, gain_dbi, losses_db);
        if snr_db < MIN_SNR_TEXT_DB {
            return Err(LinkError::SnrTooLow {
                snr_db,
                required_db: MIN_SNR_TEXT_DB,
            });
        }

        // 3. Did the burst land inside the cyclic prefix? Residual = true round trip - TA.
        let timing_residual_s =
            2.0 * geo.slant_range_m / SPEED_OF_LIGHT_M_S - burst.timing_advance_s;
        if timing_residual_s.abs() > CYCLIC_PREFIX_S {
            return Err(LinkError::TimingOutsideCp {
                residual_us: timing_residual_s.abs() * 1e6,
                limit_us: CYCLIC_PREFIX_S * 1e6,
            });
        }

        // 4. Is the carrier close enough after the phone's pre-compensation?
        let doppler = doppler_hz(geo.range_rate_m_s);
        let doppler_residual_hz = doppler + burst.freq_offset_hz;
        if doppler_residual_hz.abs() > MAX_FREQ_ERROR_HZ {
            return Err(LinkError::DopplerResidual {
                residual_hz: doppler_residual_hz.abs(),
                limit_hz: MAX_FREQ_ERROR_HZ,
            });
        }

        Ok(RelayedFrame {
            imsi: burst.imsi,
            payload: burst.payload,
            link: LinkReport {
                sat: self.id,
                beam_id: beam.beam_id,
                cell: beam.cell,
                elevation_deg: geo.elevation_deg,
                slant_range_m: geo.slant_range_m,
                snr_db,
                doppler_hz: doppler,
                doppler_residual_hz,
                timing_residual_s,
                service_delay_s: one_way_delay_s(geo.slant_range_m),
                // Only the gateway knows the feeder delay; it fills this in.
                feeder_delay_s: 0.0,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::GeoPoint;
    use crate::ids::Imsi;
    use crate::messages::Payload;
    use crate::orbit::Ephemeris;
    use crate::test_util::{CELL_1, assert_close, leo_1};

    const FARM: GeoPoint = GeoPoint::new(38.95, -100.45);

    /// LEO-1 as in the scenario: the NOC's prediction passes over cell-1 at t = 60 s.
    fn predicted() -> CircularOrbit {
        leo_1().orbit
    }

    fn plan_entry() -> PlanEntry {
        PlanEntry {
            start_s: 0.0,
            end_s: 180.0,
            beam_id: 0,
            cell: CellId(1),
            target: CELL_1,
        }
    }

    /// Truth is the prediction plus 150 m along-track; the onboard estimate is 30 m off.
    fn satellite_with_plan(plan: Vec<PlanEntry>) -> Satellite {
        let truth = predicted().with_along_track_error(150.0);
        let mut sat = Satellite::new(SatId(1), truth, 30.0, PhasedArray::default());
        sat.upload_plan(plan);
        sat
    }

    #[test]
    fn plan_getter_returns_the_uploaded_entries() {
        assert!(satellite_with_plan(vec![]).plan().is_empty());
        let entry = PlanEntry {
            start_s: 0.0,
            end_s: 30.0,
            beam_id: 0,
            cell: CellId(1),
            target: CELL_1,
        };
        assert_eq!(satellite_with_plan(vec![entry]).plan(), &[entry]);
    }

    fn path(at: GeoPoint, obstruction_db: f64) -> RadioPath {
        RadioPath {
            phone_position: at.to_ecef(),
            obstruction_db,
        }
    }

    /// A burst built by hand the way a phone would: TA and pre-compensation from the PREDICTION.
    fn burst(eph: &Ephemeris, t_s: f64, from: GeoPoint, with_precomp: bool) -> UplinkBurst {
        let g = geometry(from.to_ecef(), &eph.orbit.state_at(t_s));
        UplinkBurst {
            imsi: Imsi::new(310_170_000_000_001).unwrap(),
            payload: Payload::AttachRequest,
            timing_advance_s: 2.0 * one_way_delay_s(g.slant_range_m),
            freq_offset_hz: if with_precomp {
                -doppler_hz(g.range_rate_m_s)
            } else {
                0.0
            },
            eirp_dbw: -7.0,
        }
    }

    fn ephemeris(orbit: CircularOrbit) -> Ephemeris {
        Ephemeris {
            sat: SatId(1),
            orbit,
        }
    }

    #[test]
    fn array_gain_values() {
        let a = PhasedArray::default();
        assert_close(a.gain_dbi(0.0, 0.0), 36.0, 1e-9);
        assert_close(a.gain_dbi(1.5, 0.0), 33.0, 1e-9);
        assert_close(a.gain_dbi(0.0, 60.0), 36.0 - 3.91, 0.01);
    }

    #[test]
    fn array_beam_and_scan_limits() {
        let a = PhasedArray::default();
        assert!(a.in_beam(1.5));
        assert!(!a.in_beam(1.6));
        assert!(a.can_scan(60.0));
        assert!(!a.can_scan(60.1));
    }

    #[test]
    fn active_beams_follow_the_plan_window() {
        let sat = satellite_with_plan(vec![plan_entry()]);
        assert_eq!(sat.active_beams(179.9).count(), 1);
        assert_eq!(sat.active_beams(180.0).count(), 0);
        let beam = sat.active_beams(60.0).next().unwrap();
        assert_eq!(beam.cell, CellId(1));
        // Overhead at t = 60 s, so the beam points almost straight down.
        assert!(beam.scan_deg < 1.0);
    }

    #[test]
    fn upload_plan_replaces_the_old_plan() {
        let mut sat = satellite_with_plan(vec![plan_entry()]);
        sat.upload_plan(Vec::new());
        assert_eq!(sat.active_beams(60.0).count(), 0);
    }

    #[test]
    fn relay_happy_path() {
        let sat = satellite_with_plan(vec![plan_entry()]);
        let eph = ephemeris(predicted());
        let frame = sat
            .relay_uplink(20.0, &path(FARM, 0.0), burst(&eph, 20.0, FARM, true))
            .unwrap();
        assert_eq!(frame.link.sat, SatId(1));
        assert_eq!(frame.link.cell, CellId(1));
        assert_eq!(frame.link.beam_id, 0);
        assert_close(frame.link.elevation_deg, 60.0, 1.5);
        assert_close(frame.link.snr_db, 13.3, 0.5);
        assert_close(frame.link.doppler_hz, 22_000.0, 500.0);
        assert!(frame.link.timing_residual_s.abs() <= 0.6e-6);
        assert!(frame.link.doppler_residual_hz.abs() <= 15.0);
        assert_eq!(frame.link.feeder_delay_s, 0.0);
    }

    #[test]
    fn empty_plan_means_not_in_beam() {
        let sat = satellite_with_plan(Vec::new());
        let eph = ephemeris(predicted());
        let err = sat
            .relay_uplink(20.0, &path(FARM, 0.0), burst(&eph, 20.0, FARM, true))
            .unwrap_err();
        assert_eq!(err, LinkError::NotInBeam { sat: SatId(1) });
    }

    #[test]
    fn phone_outside_the_beam_is_not_in_beam() {
        let sat = satellite_with_plan(vec![plan_entry()]);
        let eph = ephemeris(predicted());
        // Cell-2 is about 300 km from the beam centre: far outside a 3 degree beam.
        let nebraska = GeoPoint::new(41.5, -100.0);
        let err = sat
            .relay_uplink(
                20.0,
                &path(nebraska, 0.0),
                burst(&eph, 20.0, nebraska, true),
            )
            .unwrap_err();
        assert!(matches!(err, LinkError::NotInBeam { .. }));
    }

    #[test]
    fn heavy_obstruction_means_snr_too_low() {
        let sat = satellite_with_plan(vec![plan_entry()]);
        let eph = ephemeris(predicted());
        let err = sat
            .relay_uplink(20.0, &path(FARM, 30.0), burst(&eph, 20.0, FARM, true))
            .unwrap_err();
        assert!(matches!(err, LinkError::SnrTooLow { .. }));
    }

    #[test]
    fn checks_run_in_order_snr_before_doppler() {
        let sat = satellite_with_plan(vec![plan_entry()]);
        let eph = ephemeris(predicted());
        // Both the SNR check (30 dB obstruction) and the Doppler check (no pre-compensation)
        // would fail; the SNR error proves it is evaluated first.
        let err = sat
            .relay_uplink(110.0, &path(FARM, 30.0), burst(&eph, 110.0, FARM, false))
            .unwrap_err();
        assert!(matches!(err, LinkError::SnrTooLow { .. }));
    }

    #[test]
    fn spec_sanity_snr_at_low_elevation_beam_centre() {
        let a = PhasedArray::default();
        // (slant range m, scan deg, expected SNR dB) from SPEC section 7.
        for (slant_m, scan_deg, expected_db) in [(993_000.0, 52.9, 7.5), (1_124_000.0, 56.5, 5.9)] {
            let gain = a.gain_dbi(0.0, scan_deg);
            assert_close(
                uplink_snr_db(-7.0, slant_m, gain, MISC_LOSS_DB),
                expected_db,
                0.5,
            );
        }
    }

    #[test]
    fn bad_ephemeris_breaks_the_timing_advance() {
        let sat = satellite_with_plan(vec![plan_entry()]);
        // 20 km of along-track error. At t = 110 s the satellite is far from zenith, so the range
        // error is first-order (near zenith it would be only second-order and stay inside the CP).
        let bad = ephemeris(predicted().with_along_track_error(20_000.0));
        let err = sat
            .relay_uplink(110.0, &path(FARM, 0.0), burst(&bad, 110.0, FARM, true))
            .unwrap_err();
        assert!(matches!(err, LinkError::TimingOutsideCp { .. }));
    }

    #[test]
    fn missing_doppler_precompensation_is_rejected() {
        let sat = satellite_with_plan(vec![plan_entry()]);
        let eph = ephemeris(predicted());
        let err = sat
            .relay_uplink(110.0, &path(FARM, 0.0), burst(&eph, 110.0, FARM, false))
            .unwrap_err();
        assert!(matches!(err, LinkError::DopplerResidual { .. }));
    }
}
