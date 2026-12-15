//! Ground segment: cells, beam plans and the gateway (builder and gateway come in T5).

use crate::geo::GeoPoint;
use crate::ids::CellId;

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

#[cfg(test)]
mod tests {
    use super::*;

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
}
