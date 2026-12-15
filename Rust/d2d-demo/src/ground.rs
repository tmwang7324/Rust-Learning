//! Ground segment: cells, the NOC's beam-plan builder and the gateway.

use crate::error::LinkError;
use crate::geo::{GeoPoint, elevation_deg};
use crate::ids::{CellId, SatId};
use crate::messages::RelayedFrame;
use crate::orbit::{Ephemeris, StateVector};
use crate::radio::{FEEDER_MIN_ELEVATION_DEG, MIN_ELEVATION_DEG, geometry, one_way_delay_s};
use std::collections::BTreeMap;

/// Length of one beam-planning slot in seconds.
pub const SLOT_S: f64 = 30.0;

/// A coverage cell on the ground.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cell {
    /// Cell identifier.
    pub id: CellId,
    /// Human-readable name.
    pub name: &'static str,
    /// Centre of the cell, where a beam is pointed.
    pub center: GeoPoint,
}

/// One instruction in a satellite's beam plan: point beam `beam_id` at `target` during a window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlanEntry {
    /// Window start in seconds (inclusive).
    pub start_s: f64,
    /// Window end in seconds (exclusive).
    pub end_s: f64,
    /// Which of the satellite's beams to use.
    pub beam_id: u8,
    /// The cell this beam serves.
    pub cell: CellId,
    /// Where on the ground the beam points.
    pub target: GeoPoint,
}

impl PlanEntry {
    /// True while the entry applies. Half-open `[start, end)` so back-to-back slots never overlap.
    pub fn is_active(&self, t_s: f64) -> bool {
        self.start_s <= t_s && t_s < self.end_s
    }
}

/// The NOC's planner: for every slot `[k * SLOT_S, (k + 1) * SLOT_S)` up to `horizon_s`, each
/// cell is assigned to the satellite with the highest PREDICTED elevation at slot start, among
/// those that are at least `MIN_ELEVATION_DEG` at both slot start and slot end.
///
/// Checking both ends matters: a satellite that is high at the start can set mid-slot, and the
/// beam would then point at a cell the satellite can no longer serve. `beam_id` is the index of
/// the cell among the cells that satellite serves in that slot (0, 1, ...). Satellites that
/// serve nothing get no map entry.
pub fn build_beam_plans(
    cells: &[Cell],
    ephemerides: &[Ephemeris],
    horizon_s: f64,
) -> BTreeMap<SatId, Vec<PlanEntry>> {
    let mut plans: BTreeMap<SatId, Vec<PlanEntry>> = BTreeMap::new();
    let slot_count = (horizon_s / SLOT_S).ceil() as u32;

    for slot in 0..slot_count {
        let start_s = f64::from(slot) * SLOT_S;
        let end_s = start_s + SLOT_S;
        // How many beams each satellite has already used in this slot.
        let mut beams_used: BTreeMap<SatId, u8> = BTreeMap::new();

        for cell in cells {
            let ground = cell.center.to_ecef();
            let elevation_at =
                |eph: &Ephemeris, t_s: f64| elevation_deg(ground, eph.orbit.state_at(t_s).position);

            let best = ephemerides
                .iter()
                .filter(|eph| {
                    elevation_at(eph, start_s) >= MIN_ELEVATION_DEG
                        && elevation_at(eph, end_s) >= MIN_ELEVATION_DEG
                })
                .max_by(|a, b| elevation_at(a, start_s).total_cmp(&elevation_at(b, start_s)));

            if let Some(eph) = best {
                let used = beams_used.entry(eph.sat).or_insert(0);
                plans.entry(eph.sat).or_default().push(PlanEntry {
                    start_s,
                    end_s,
                    beam_id: *used,
                    cell: cell.id,
                    target: cell.center,
                });
                *used += 1;
            }
        }
    }
    plans
}

/// The ground station that receives the satellite's feeder link and hands frames to the core.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gateway {
    /// Human-readable name.
    pub name: &'static str,
    /// Where the dish stands.
    pub location: GeoPoint,
}

impl Gateway {
    /// Receives a frame from satellite `sat`, which is at `sat_state` right now. Below
    /// `FEEDER_MIN_ELEVATION_DEG` the feeder link is down; otherwise the one-way feeder delay is
    /// written into the frame's link report (only the gateway can know it).
    pub fn receive(
        &self,
        sat: SatId,
        sat_state: &StateVector,
        mut frame: RelayedFrame,
    ) -> Result<RelayedFrame, LinkError> {
        let geo = geometry(self.location.to_ecef(), sat_state);
        if geo.elevation_deg < FEEDER_MIN_ELEVATION_DEG {
            return Err(LinkError::FeederLinkDown {
                sat,
                elevation_deg: geo.elevation_deg,
            });
        }
        frame.link.feeder_delay_s = one_way_delay_s(geo.slant_range_m);
        Ok(frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::Imsi;
    use crate::messages::Payload;
    use crate::orbit::CircularOrbit;
    use crate::radio::LinkReport;

    #[test]
    fn plan_entry_window_is_half_open() {
        let e = PlanEntry {
            start_s: 30.0,
            end_s: 60.0,
            beam_id: 0,
            cell: CellId(1),
            target: GeoPoint::new(0.0, 0.0),
        };
        assert!(!e.is_active(29.9));
        assert!(e.is_active(30.0));
        assert!(e.is_active(59.9));
        assert!(!e.is_active(60.0));
    }

    const CELL_1: GeoPoint = GeoPoint::new(38.9, -100.5);
    const GATEWAY: Gateway = Gateway {
        name: "Colorado GW",
        location: GeoPoint::new(39.3, -103.7),
    };

    fn cell_1() -> Cell {
        Cell {
            id: CellId(1),
            name: "Kansas-West",
            center: CELL_1,
        }
    }

    /// The two scenario satellites as the NOC predicts them (SPEC section 8).
    fn ephemerides() -> Vec<Ephemeris> {
        let leo1 = CircularOrbit::passing_over(550_000.0, 53.0, CELL_1, 60.0).unwrap();
        let leo2 = CircularOrbit::passing_over(550_000.0, 53.0, GeoPoint::new(38.9, -102.5), 420.0)
            .unwrap();
        vec![
            Ephemeris {
                sat: SatId(1),
                orbit: leo1,
            },
            Ephemeris {
                sat: SatId(2),
                orbit: leo2,
            },
        ]
    }

    /// Is any entry for `cell` in this satellite's plan active at `t_s`?
    fn covers(plans: &BTreeMap<SatId, Vec<PlanEntry>>, sat: SatId, cell: u16, t_s: f64) -> bool {
        plans
            .get(&sat)
            .is_some_and(|p| p.iter().any(|e| e.cell == CellId(cell) && e.is_active(t_s)))
    }

    #[test]
    fn plan_covers_cell_1_with_leo_1_then_leo_2() {
        let plans = build_beam_plans(&[cell_1()], &ephemerides(), 600.0);
        // Slot-aligned windows from SPEC section 8: LEO-1 [0, 180), LEO-2 [330, 570).
        for t in [0.0, 29.9, 100.0, 179.9] {
            assert!(covers(&plans, SatId(1), 1, t), "LEO-1 should cover t={t}");
            assert!(!covers(&plans, SatId(2), 1, t));
        }
        for t in [330.0, 450.0, 569.9] {
            assert!(covers(&plans, SatId(2), 1, t), "LEO-2 should cover t={t}");
            assert!(!covers(&plans, SatId(1), 1, t));
        }
    }

    #[test]
    fn plan_has_nothing_for_cell_1_in_the_gap() {
        let plans = build_beam_plans(&[cell_1()], &ephemerides(), 600.0);
        for t in [180.0, 195.0, 250.0, 329.9, 570.0, 599.9] {
            assert!(!covers(&plans, SatId(1), 1, t), "LEO-1 at t={t}");
            assert!(!covers(&plans, SatId(2), 1, t), "LEO-2 at t={t}");
        }
    }

    #[test]
    fn slot_needs_elevation_at_start_and_end() {
        // Slot [180, 210) starts at ~29 deg elevation (>= 25) but ends after LEO-1 sets
        // (~194 s), so the end check alone must exclude it.
        let eph = ephemerides();
        let start = elevation_deg(CELL_1.to_ecef(), eph[0].orbit.state_at(180.0).position);
        let end = elevation_deg(CELL_1.to_ecef(), eph[0].orbit.state_at(210.0).position);
        assert!(start >= MIN_ELEVATION_DEG && end < MIN_ELEVATION_DEG);
        let plans = build_beam_plans(&[cell_1()], &eph, 600.0);
        assert!(!covers(&plans, SatId(1), 1, 180.0));
    }

    #[test]
    fn two_cells_get_distinct_beam_ids_on_one_satellite() {
        let cell_2 = Cell {
            id: CellId(2),
            name: "Nebraska",
            center: GeoPoint::new(41.5, -100.0),
        };
        let plans = build_beam_plans(&[cell_1(), cell_2], &ephemerides(), 600.0);
        let in_slot_0: Vec<&PlanEntry> = plans[&SatId(1)]
            .iter()
            .filter(|e| e.is_active(10.0))
            .collect();
        assert_eq!(in_slot_0.len(), 2);
        assert_eq!(in_slot_0[0].beam_id, 0);
        assert_eq!(in_slot_0[1].beam_id, 1);
    }

    #[test]
    fn gateway_accepts_a_high_satellite_and_fills_feeder_delay() {
        let eph = ephemerides();
        let state = eph[0].orbit.state_at(20.0);
        let out = GATEWAY.receive(SatId(1), &state, frame()).unwrap();
        let delay = out.link.feeder_delay_s;
        assert!((1.9e-3..=3.1e-3).contains(&delay), "feeder delay {delay}");
    }

    #[test]
    fn gateway_rejects_a_satellite_below_ten_degrees() {
        let eph = ephemerides();
        let state = eph[0].orbit.state_at(400.0);
        let err = GATEWAY.receive(SatId(1), &state, frame()).unwrap_err();
        assert!(matches!(
            err,
            LinkError::FeederLinkDown { sat: SatId(1), .. }
        ));
    }

    /// A relayed frame with a blank link report, as it leaves the satellite.
    fn frame() -> RelayedFrame {
        RelayedFrame {
            imsi: Imsi::new(1).unwrap(),
            payload: Payload::AttachRequest,
            link: LinkReport {
                sat: SatId(1),
                beam_id: 0,
                cell: CellId(1),
                elevation_deg: 60.0,
                slant_range_m: 600_000.0,
                snr_db: 10.0,
                doppler_hz: 0.0,
                doppler_residual_hz: 0.0,
                timing_residual_s: 0.0,
                service_delay_s: 0.002,
                feeder_delay_s: 0.0,
            },
        }
    }
}
