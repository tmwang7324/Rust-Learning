//! The demo world and its 12-event script (SPEC section 8).

use crate::core_network::CoreNetwork;
use crate::error::{ConfigError, NetworkError};
use crate::geo::GeoPoint;
use crate::ground::{Cell, Gateway};
use crate::ids::{CellId, Imsi, SatId};
use crate::messages::Payload;
use crate::network::{Delivery, Network};
use crate::orbit::{CircularOrbit, Ephemeris};
use crate::phone::Phone;
use crate::satellite::{PhasedArray, Satellite};

/// How far ahead the NOC plans beams, seconds.
pub const HORIZON_S: f64 = 600.0;
/// Orbit altitude of both satellites (a public LEO shell; illustrative).
const ALTITUDE_M: f64 = 550_000.0;
/// Orbit inclination of both satellites, degrees.
const INCLINATION_DEG: f64 = 53.0;
/// How far the real satellites are from their broadcast ephemeris, along the track (illustrative).
const PREDICTION_ERROR_M: f64 = 150.0;
/// How far a satellite's own position estimate is from the truth, along the track (illustrative).
const ONBOARD_ERROR_M: f64 = 30.0;
/// Fixed seed so the core's challenges, and therefore the output, are the same on every run.
const CORE_SEED: u64 = 0x2545_F491_4F6C_DD1D;
/// Body of the text that `main` sends when a voice emergency call is refused for weak signal.
pub const EMERGENCY_FALLBACK_TEXT: &str = "Emergency: voice link too weak, sending text";
/// SIM key shared by every provisioned phone. TOY value, not a real secret.
const SIM_KEY: u64 = 0x5EC2_E7D0_0D1E_F00D;

/// What a phone does at one moment.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// Register with the network.
    Attach,
    /// Send a text message.
    Sms {
        /// Recipient.
        to: &'static str,
        /// Message text.
        body: String,
    },
    /// Start a voice emergency call.
    EmergencyCall,
    /// Send a text-only emergency message.
    EmergencyText {
        /// Message text.
        body: &'static str,
    },
}

/// One scripted step: at `t_s`, `phone` performs `action`.
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    /// Scenario time in seconds.
    pub t_s: f64,
    /// Name of the acting phone (matches `Phone::name`).
    pub phone: &'static str,
    /// What it does.
    pub action: Action,
}

/// The simulated system plus the handsets. Phones sit beside the network, not inside it, so an
/// event can borrow a phone and the network mutably at the same time (GRILL Q19c).
pub struct World {
    /// Satellites, gateway and core.
    pub network: Network,
    /// The handsets, looked up by name.
    pub phones: Vec<Phone>,
}

impl World {
    /// Runs one event through the network.
    ///
    /// Borrowing: the phone is found by iterating `self.phones` directly instead of through a
    /// `&self` helper. A helper would borrow all of `self`, and `self.network` could not then be
    /// borrowed mutably; touching two fields separately is fine.
    ///
    /// # Panics
    /// If `event.phone` names no phone in this world. The scenario is static, so that is a
    /// programming error, not a runtime condition.
    pub fn run_event(&mut self, event: &Event) -> Result<Delivery, NetworkError> {
        let phone = self
            .phones
            .iter()
            .find(|p| p.name == event.phone)
            .unwrap_or_else(|| panic!("scenario names unknown phone {:?}", event.phone));
        let t_s = event.t_s;
        let payload = match &event.action {
            Action::Attach => return self.network.attach(t_s, phone),
            Action::Sms { to, body } => Payload::Sms {
                to: (*to).to_string(),
                body: body.clone(),
            },
            Action::EmergencyCall => Payload::EmergencyCall {
                location: phone.location(),
            },
            Action::EmergencyText { body } => Payload::EmergencyText {
                location: phone.location(),
                body: (*body).to_string(),
            },
        };
        self.network.uplink(t_s, phone, payload)
    }
}

/// The two coverage cells.
pub fn cells() -> [Cell; 2] {
    [
        Cell {
            id: CellId(1),
            name: "Kansas-West",
            center: GeoPoint::new(38.90, -100.50),
        },
        Cell {
            id: CellId(2),
            name: "Nebraska",
            center: GeoPoint::new(41.50, -100.00),
        },
    ]
}

/// The gateway that terminates the feeder links.
pub fn gateway() -> Gateway {
    Gateway {
        name: "Colorado GW",
        location: GeoPoint::new(39.30, -103.70),
    }
}

/// Builds the network (two satellites, one gateway, two cells) and the five phones.
pub fn build() -> Result<World, ConfigError> {
    let cells = cells();
    // The NOC and the phones know only these predictions; the satellites fly slightly different
    // "truth" orbits (`PREDICTION_ERROR_M` along the track).
    let predicted = [
        Ephemeris {
            sat: SatId(1),
            orbit: CircularOrbit::passing_over(ALTITUDE_M, INCLINATION_DEG, cells[0].center, 60.0)?,
        },
        Ephemeris {
            sat: SatId(2),
            orbit: CircularOrbit::passing_over(
                ALTITUDE_M,
                INCLINATION_DEG,
                GeoPoint::new(38.90, -102.50),
                420.0,
            )?,
        },
    ];
    let satellites = predicted
        .iter()
        .map(|eph| {
            Satellite::new(
                eph.sat,
                eph.orbit.with_along_track_error(PREDICTION_ERROR_M),
                ONBOARD_ERROR_M,
                PhasedArray::default(),
            )
        })
        .collect();

    let farm = Phone::new(
        "farm",
        Imsi::new(310_170_000_000_001)?,
        SIM_KEY,
        GeoPoint::new(38.95, -100.45),
    );
    let cabin = Phone::new(
        "cabin",
        Imsi::new(310_170_000_000_002)?,
        SIM_KEY,
        GeoPoint::new(38.85, -100.60),
    )
    .under_trees(16.0);
    // Never provisioned in the core: the network does not know this SIM.
    let stranger = Phone::new(
        "stranger",
        Imsi::new(999_990_000_000_777)?,
        SIM_KEY,
        GeoPoint::new(38.92, -100.52),
    );
    let hiker = Phone::new(
        "hiker",
        Imsi::new(310_170_000_000_004)?,
        SIM_KEY,
        GeoPoint::new(41.45, -100.05),
    );
    let lisbon = Phone::new(
        "lisbon",
        Imsi::new(310_170_000_000_005)?,
        SIM_KEY,
        GeoPoint::new(38.72, -9.14),
    );
    let phones = vec![farm, cabin, stranger, hiker, lisbon];

    let mut core = CoreNetwork::new(CORE_SEED);
    for phone in phones.iter().filter(|p| p.name != "stranger") {
        core.provision(phone.imsi(), SIM_KEY);
    }

    let network = Network::new(
        satellites,
        predicted.to_vec(),
        gateway(),
        core,
        &cells,
        HORIZON_S,
    );
    Ok(World { network, phones })
}

/// The 12-event script. A separate `Vec` (not stored in `World`) so a loop over the events can
/// call `world.run_event` without borrowing the world twice (GRILL Q19b).
pub fn events() -> Vec<Event> {
    let at = |t_s, phone, action| Event { t_s, phone, action };
    let sms = |body: &str| Action::Sms {
        to: "mum",
        body: body.to_string(),
    };
    vec![
        at(20.0, "farm", Action::Attach),
        at(30.0, "cabin", Action::Attach),
        at(45.0, "stranger", Action::Attach),
        at(50.0, "farm", sms("Running late, all fine")),
        at(70.0, "cabin", Action::EmergencyCall),
        at(100.0, "stranger", Action::EmergencyCall),
        at(110.0, "farm", sms(&"x".repeat(200))),
        at(130.0, "hiker", sms("Anyone there?")),
        at(140.0, "lisbon", sms("Hello from Lisbon")),
        at(240.0, "farm", sms("Still waiting for a satellite")),
        at(420.0, "farm", sms("Back in coverage")),
        at(450.0, "cabin", sms("Still OK")),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_are_in_time_order_and_name_real_phones() {
        let world = build().unwrap();
        let events = events();
        assert!(events.windows(2).all(|w| w[0].t_s <= w[1].t_s));
        for e in &events {
            assert!(world.phones.iter().any(|p| p.name == e.phone), "{e:?}");
        }
    }

    #[test]
    #[should_panic(expected = "unknown phone")]
    fn unknown_phone_panics_with_a_clear_message() {
        let mut world = build().unwrap();
        let event = Event {
            t_s: 0.0,
            phone: "nobody",
            action: Action::Attach,
        };
        let _ = world.run_event(&event);
    }
}
