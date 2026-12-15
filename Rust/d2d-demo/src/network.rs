//! The whole chain wired together: phone, satellite, gateway and core network.

use crate::core_network::CoreNetwork;
use crate::error::NetworkError;
use crate::ground::{Cell, Gateway, build_beam_plans};
use crate::messages::{CoreReply, Payload};
use crate::orbit::Ephemeris;
use crate::phone::Phone;
use crate::radio::LinkReport;
use crate::satellite::Satellite;

/// What a successful uplink returns: the core's answer and how the radio link looked.
#[derive(Debug, Clone, PartialEq)]
pub struct Delivery {
    /// The core network's reply.
    pub reply: CoreReply,
    /// The link measurements, including the feeder delay filled in by the gateway.
    pub link: LinkReport,
}

/// Owns every part of the system and runs requests through it.
pub struct Network {
    satellites: Vec<Satellite>,
    gateway: Gateway,
    core: CoreNetwork,
    ephemerides: Vec<Ephemeris>,
}

impl Network {
    /// Builds beam plans from `ephemerides` and uploads one to each satellite. The plan `Vec`s
    /// are moved into the satellites, so the NOC keeps no copy. A satellite with no plan entries
    /// gets an empty plan (no beams on).
    pub fn new(
        mut satellites: Vec<Satellite>,
        ephemerides: Vec<Ephemeris>,
        gateway: Gateway,
        core: CoreNetwork,
        cells: &[Cell],
        horizon_s: f64,
    ) -> Self {
        let mut plans = build_beam_plans(cells, &ephemerides, horizon_s);
        for satellite in &mut satellites {
            // `remove` hands out the owned Vec; `unwrap_or_default` covers a satellite with no plan.
            satellite.upload_plan(plans.remove(&satellite.id()).unwrap_or_default());
        }
        Self {
            satellites,
            gateway,
            core,
            ephemerides,
        }
    }

    /// The broadcast ephemerides (what phones know about the constellation).
    pub fn ephemerides(&self) -> &[Ephemeris] {
        &self.ephemerides
    }

    /// Sends `payload` from `phone` through the whole chain: select a satellite, prepare the
    /// burst, relay it, pass the gateway, then let the core handle it.
    ///
    /// Borrowing: `sat` borrows `self.satellites` and `eph` borrows `self.ephemerides`, while
    /// `self.core.handle` needs `&mut self.core`. The satellite borrow ends at the owned
    /// `RelayedFrame` and the `Copy` `StateVector`: `sat` is not used after `truth_state`
    /// (non-lexical lifetimes end a borrow at its last use). Even without that, the borrows
    /// touch different fields, which the compiler allows. What would NOT compile is calling a
    /// `&self` method of `Network` while `self.core` is borrowed mutably: such a method borrows
    /// the whole struct.
    pub fn uplink(
        &mut self,
        t_s: f64,
        phone: &Phone,
        payload: Payload,
    ) -> Result<Delivery, NetworkError> {
        let eph = phone.select_satellite(t_s, &self.ephemerides)?;
        let burst = phone.prepare_burst(t_s, eph, payload);

        let sat = self
            .satellites
            .iter()
            .find(|s| s.id() == eph.sat)
            .ok_or(NetworkError::UnknownSatellite(eph.sat))?;
        let frame = sat.relay_uplink(t_s, &phone.radio_path(), burst)?;
        let sat_state = sat.truth_state(t_s);
        // The satellite borrow ends here: `frame` and `sat_state` are owned values.

        let frame = self.gateway.receive(eph.sat, &sat_state, frame)?;
        let link = frame.link.clone();
        let reply = self.core.handle(frame)?;
        Ok(Delivery { reply, link })
    }

    /// Registers `phone`: attach request, expect a challenge, answer it, expect `Registered`.
    /// Both steps happen at `t_s` (the exchange is much shorter than the simulation's resolution).
    pub fn attach(&mut self, t_s: f64, phone: &Phone) -> Result<Delivery, NetworkError> {
        let challenge = self.uplink(t_s, phone, Payload::AttachRequest)?;
        let CoreReply::Challenge { rand } = challenge.reply else {
            return Err(NetworkError::UnexpectedReply {
                expected: "a challenge",
                got: challenge.reply,
            });
        };
        let response = Payload::AuthResponse {
            res: phone.answer_challenge(rand),
        };
        let registered = self.uplink(t_s, phone, response)?;
        match registered.reply {
            CoreReply::Registered => Ok(registered),
            got => Err(NetworkError::UnexpectedReply {
                expected: "registered",
                got,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::{CoreError, LinkError};
    use crate::geo::GeoPoint;
    use crate::ids::{CellId, Imsi, SatId};
    use crate::orbit::CircularOrbit;
    use crate::satellite::PhasedArray;

    const CELL_1: GeoPoint = GeoPoint::new(38.9, -100.5);
    const KEY: u64 = 0x1234;

    fn farm() -> Phone {
        Phone::new(
            "farm",
            Imsi::new(310_170_000_000_001).unwrap(),
            KEY,
            GeoPoint::new(38.95, -100.45),
        )
    }

    /// Satellite hardware for the given ids: truth is the prediction plus 150 m along-track.
    fn satellites(ids: &[u8]) -> Vec<Satellite> {
        let ephemerides = predicted();
        ids.iter()
            .map(|&id| {
                let eph = ephemerides.iter().find(|e| e.sat == SatId(id)).unwrap();
                Satellite::new(
                    SatId(id),
                    eph.orbit.with_along_track_error(150.0),
                    30.0,
                    PhasedArray::default(),
                )
            })
            .collect()
    }

    fn network_with(ephemerides: Vec<Ephemeris>, satellites: Vec<Satellite>) -> Network {
        let mut core = CoreNetwork::new(0x2545_F491_4F6C_DD1D);
        core.provision(farm().imsi(), KEY);
        let cells = [Cell {
            id: CellId(1),
            name: "Kansas-West",
            center: CELL_1,
        }];
        let gateway = Gateway {
            name: "Colorado GW",
            location: GeoPoint::new(39.3, -103.7),
        };
        Network::new(satellites, ephemerides, gateway, core, &cells, 600.0)
    }

    fn predicted() -> Vec<Ephemeris> {
        vec![
            Ephemeris {
                sat: SatId(1),
                orbit: CircularOrbit::passing_over(550_000.0, 53.0, CELL_1, 60.0).unwrap(),
            },
            Ephemeris {
                sat: SatId(2),
                orbit: CircularOrbit::passing_over(
                    550_000.0,
                    53.0,
                    GeoPoint::new(38.9, -102.5),
                    420.0,
                )
                .unwrap(),
            },
        ]
    }

    fn network() -> Network {
        network_with(predicted(), satellites(&[1, 2]))
    }

    fn sms(body: &str) -> Payload {
        Payload::Sms {
            to: "mum".into(),
            body: body.into(),
        }
    }

    #[test]
    fn farm_attaches_at_t_20() {
        let mut net = network();
        let delivery = net.attach(20.0, &farm()).unwrap();
        assert_eq!(delivery.reply, CoreReply::Registered);
        assert_eq!(delivery.link.sat, SatId(1));
        assert!(
            delivery.link.feeder_delay_s > 0.0,
            "gateway fills the delay"
        );
    }

    #[test]
    fn ephemeris_for_a_satellite_the_network_lacks_is_an_error() {
        // The ephemeris says "LEO-9", but only LEO-1 exists as hardware.
        let mut eph = predicted();
        eph.truncate(1);
        eph[0].sat = SatId(9);
        let mut net = network_with(eph, satellites(&[1]));
        let err = net.attach(20.0, &farm()).unwrap_err();
        assert!(matches!(err, NetworkError::UnknownSatellite(SatId(9))));
    }

    #[test]
    fn phone_with_no_satellite_gets_a_link_error() {
        let mut net = network();
        let lisbon = Phone::new(
            "lisbon",
            Imsi::new(310_170_000_000_005).unwrap(),
            KEY,
            GeoPoint::new(38.72, -9.14),
        );
        let err = net.uplink(140.0, &lisbon, sms("hi")).unwrap_err();
        assert!(matches!(
            err,
            NetworkError::Link(LinkError::NoSatelliteInView { .. })
        ));
    }

    #[test]
    fn sms_before_attach_is_a_core_error() {
        let mut net = network();
        let err = net.uplink(50.0, &farm(), sms("hi")).unwrap_err();
        assert!(matches!(
            err,
            NetworkError::Core(CoreError::NotRegistered(_))
        ));
    }

    #[test]
    fn sms_after_attach_is_delivered_and_switches_path_on_the_second_pass() {
        let mut net = network();
        net.attach(20.0, &farm()).unwrap();
        let first = net.uplink(50.0, &farm(), sms("hi")).unwrap();
        assert_eq!(
            first.reply,
            CoreReply::Delivered {
                receipt: 1,
                path_switched_from: None
            }
        );
        let second = net.uplink(420.0, &farm(), sms("again")).unwrap();
        assert_eq!(second.link.sat, SatId(2));
        assert_eq!(
            second.reply,
            CoreReply::Delivered {
                receipt: 2,
                path_switched_from: Some(SatId(1))
            }
        );
    }

    #[test]
    fn exposes_the_ephemerides_it_was_built_with() {
        assert_eq!(network().ephemerides().len(), 2);
    }
}
