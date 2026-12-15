//! The carrier core network: subscribers, toy authentication, registration and service dispatch.

use crate::error::CoreError;
use crate::ids::{Imsi, SatId};
use crate::messages::{CoreReply, Payload, RelayedFrame};
use crate::services::{EmergencyService, Service, ServiceContext, ServiceKind, SmsService};
use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, HashMap};
use std::hash::{Hash, Hasher};

/// TOY challenge-response. NOT 5G-AKA and NOT real cryptography: `DefaultHasher` is a general
/// purpose hash with no security promise. It only shows the shape of the exchange: the SIM and
/// the core both hold `key`, the core sends a random `rand`, and the phone proves it knows `key`
/// by returning the same function of `(key, rand)`. `DefaultHasher::new()` uses fixed keys, so
/// the result is repeatable run after run, which keeps the demo deterministic. But std leaves
/// the hash algorithm unspecified, so the values are only stable within one toolchain: a Rust
/// upgrade may change them.
pub fn toy_auth(key: u64, rand: u64) -> u64 {
    let mut hasher = DefaultHasher::new();
    (key, rand).hash(&mut hasher);
    hasher.finish()
}

/// What the core remembers about a registered phone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UeContext {
    /// The satellite the phone's traffic last arrived through.
    pub serving_sat: SatId,
}

/// A tiny xorshift random number generator, so the demo needs no `rand` crate and is repeatable.
/// NOT suitable for anything security related.
struct XorShift64 {
    state: u64,
}

impl XorShift64 {
    fn new(seed: u64) -> Self {
        // xorshift gets stuck at 0 forever, so map a zero seed to an arbitrary non-zero one.
        Self {
            state: if seed == 0 {
                0x9E37_79B9_7F4A_7C15
            } else {
                seed
            },
        }
    }

    /// Named `next_u64`, not `gen`: `gen` is a reserved keyword in edition 2024.
    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }
}

/// The core network. Maps are `BTreeMap` so any iteration order is deterministic.
pub struct CoreNetwork {
    subscribers: BTreeMap<Imsi, u64>,
    /// Outstanding challenges: imsi -> rand.
    pending: BTreeMap<Imsi, u64>,
    contexts: BTreeMap<Imsi, UeContext>,
    /// Lookup only, never iterated, so HashMap order can't reach stdout (GRILL Q20: teaches
    /// HashMap vs BTreeMap).
    services: HashMap<ServiceKind, Box<dyn Service>>,
    rng: XorShift64,
}

impl CoreNetwork {
    /// Creates a core with the SMS and emergency services registered; `seed` fixes the challenges.
    pub fn new(seed: u64) -> Self {
        let mut core = Self {
            subscribers: BTreeMap::new(),
            pending: BTreeMap::new(),
            contexts: BTreeMap::new(),
            services: HashMap::new(),
            rng: XorShift64::new(seed),
        };
        core.register_service(ServiceKind::Sms, Box::new(SmsService::default()));
        core.register_service(
            ServiceKind::Emergency,
            Box::new(EmergencyService::default()),
        );
        core
    }

    /// Adds a subscriber and the SIM key shared with the phone.
    pub fn provision(&mut self, imsi: Imsi, key: u64) {
        self.subscribers.insert(imsi, key);
    }

    /// Plugs in (or replaces) the service that handles `kind`.
    pub fn register_service(&mut self, kind: ServiceKind, service: Box<dyn Service>) {
        self.services.insert(kind, service);
    }

    /// True once the subscriber has completed authentication.
    pub fn is_registered(&self, imsi: Imsi) -> bool {
        self.contexts.contains_key(&imsi)
    }

    /// Processes one frame that came through the gateway.
    pub fn handle(&mut self, frame: RelayedFrame) -> Result<CoreReply, CoreError> {
        let imsi = frame.imsi;
        // Listing every variant (no wildcard) means a new `Payload` variant will not compile until
        // someone decides what the core does with it.
        match &frame.payload {
            Payload::AttachRequest => self.challenge(imsi),
            Payload::AuthResponse { res } => self.authenticate(imsi, *res, frame.link.sat),
            Payload::Sms { .. } => self.serve(ServiceKind::Sms, frame),
            Payload::EmergencyCall { .. } | Payload::EmergencyText { .. } => {
                self.serve(ServiceKind::Emergency, frame)
            }
        }
    }

    /// Step 1 of registration: remember a fresh random number for this subscriber.
    fn challenge(&mut self, imsi: Imsi) -> Result<CoreReply, CoreError> {
        if !self.subscribers.contains_key(&imsi) {
            return Err(CoreError::UnknownSubscriber(imsi));
        }
        let rand = self.rng.next_u64();
        self.pending.insert(imsi, rand);
        Ok(CoreReply::Challenge { rand })
    }

    /// Step 2 of registration: check the phone's answer against our own computation.
    fn authenticate(&mut self, imsi: Imsi, res: u64, sat: SatId) -> Result<CoreReply, CoreError> {
        // `remove`: a challenge can be answered once, so a failed guess needs a new attach.
        let rand = self
            .pending
            .remove(&imsi)
            .ok_or(CoreError::NoPendingChallenge(imsi))?;
        let key = *self
            .subscribers
            .get(&imsi)
            .ok_or(CoreError::UnknownSubscriber(imsi))?;
        if res != toy_auth(key, rand) {
            return Err(CoreError::AuthFailed(imsi));
        }
        self.contexts.insert(imsi, UeContext { serving_sat: sat });
        Ok(CoreReply::Registered)
    }

    /// Dispatches a service payload, applying the registration and path-switch rules.
    ///
    /// The serving-satellite context is updated BEFORE the service runs and stays updated even
    /// if the service then refuses: the phone really did move to the new satellite, whatever
    /// happens to its request. The refused request's error carries no switch information, and
    /// the next request via the same satellite reports `path_switched_from: None`.
    fn serve(&mut self, kind: ServiceKind, frame: RelayedFrame) -> Result<CoreReply, CoreError> {
        let imsi = frame.imsi;
        let registered = self.is_registered(imsi);
        // Emergency traffic is "limited service": allowed without registration.
        if !registered && !frame.payload.is_emergency() {
            return Err(CoreError::NotRegistered(imsi));
        }

        // Moving to a new satellite only updates the context; no re-authentication.
        let mut path_switched_from = None;
        if let Some(ctx) = self.contexts.get_mut(&imsi)
            && ctx.serving_sat != frame.link.sat
        {
            path_switched_from = Some(ctx.serving_sat);
            ctx.serving_sat = frame.link.sat;
        }

        let ctx = ServiceContext {
            imsi,
            registered,
            link: frame.link,
            path_switched_from,
        };
        let service = self
            .services
            .get_mut(&kind)
            .ok_or(CoreError::NoService(kind))?;
        service
            .handle(&ctx, &frame.payload)
            .map_err(|source| CoreError::Service { kind, source })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::GeoPoint;
    use crate::services::SmsError;
    use crate::test_util::{sample_link, sms};

    const KEY: u64 = 0xABCD;

    fn imsi(n: u64) -> Imsi {
        Imsi::new(n).unwrap()
    }

    fn core() -> CoreNetwork {
        let mut core = CoreNetwork::new(7);
        core.provision(imsi(1), KEY);
        core
    }

    /// A frame as the gateway would hand it over, built by hand (no radio involved).
    fn frame(who: Imsi, payload: Payload, sat: u8, snr_db: f64) -> RelayedFrame {
        RelayedFrame {
            imsi: who,
            payload,
            link: sample_link(sat, snr_db),
        }
    }

    /// Runs the two-step attach for `who` through satellite `sat`.
    fn attach(core: &mut CoreNetwork, who: Imsi, sat: u8) {
        let CoreReply::Challenge { rand } = core
            .handle(frame(who, Payload::AttachRequest, sat, 10.0))
            .unwrap()
        else {
            panic!("expected a challenge");
        };
        let res = Payload::AuthResponse {
            res: toy_auth(KEY, rand),
        };
        assert_eq!(
            core.handle(frame(who, res, sat, 10.0)).unwrap(),
            CoreReply::Registered
        );
    }

    #[test]
    fn toy_auth_is_deterministic_and_depends_on_both_inputs() {
        assert_eq!(toy_auth(1, 2), toy_auth(1, 2));
        assert_ne!(toy_auth(1, 2), toy_auth(1, 3));
        assert_ne!(toy_auth(1, 2), toy_auth(2, 2));
    }

    #[test]
    fn rng_is_repeatable_and_never_stuck() {
        let mut a = XorShift64::new(5);
        let mut b = XorShift64::new(5);
        assert_eq!(a.next_u64(), b.next_u64());
        assert_ne!(a.next_u64(), a.next_u64());
        assert_ne!(XorShift64::new(0).next_u64(), 0);
    }

    #[test]
    fn attach_then_auth_registers() {
        let mut core = core();
        assert!(!core.is_registered(imsi(1)));
        attach(&mut core, imsi(1), 1);
        assert!(core.is_registered(imsi(1)));
    }

    #[test]
    fn wrong_response_fails_authentication() {
        let mut core = core();
        core.handle(frame(imsi(1), Payload::AttachRequest, 1, 10.0))
            .unwrap();
        let bad = Payload::AuthResponse { res: 0 };
        let err = core
            .handle(frame(imsi(1), bad.clone(), 1, 10.0))
            .unwrap_err();
        assert!(matches!(err, CoreError::AuthFailed(_)));
        assert!(!core.is_registered(imsi(1)));
        // The wrong answer used up the challenge: a second response has nothing to answer.
        let err = core.handle(frame(imsi(1), bad, 1, 10.0)).unwrap_err();
        assert!(matches!(err, CoreError::NoPendingChallenge(_)));
    }

    #[test]
    fn response_without_challenge_is_rejected() {
        let mut core = core();
        let res = Payload::AuthResponse { res: 1 };
        let err = core.handle(frame(imsi(1), res, 1, 10.0)).unwrap_err();
        assert!(matches!(err, CoreError::NoPendingChallenge(_)));
    }

    #[test]
    fn unknown_imsi_cannot_attach() {
        let mut core = core();
        let err = core
            .handle(frame(imsi(999), Payload::AttachRequest, 1, 10.0))
            .unwrap_err();
        assert!(matches!(err, CoreError::UnknownSubscriber(_)));
    }

    #[test]
    fn sms_before_attach_is_not_registered() {
        let mut core = core();
        let err = core.handle(frame(imsi(1), sms("hi"), 1, 10.0)).unwrap_err();
        assert!(matches!(err, CoreError::NotRegistered(_)));
    }

    #[test]
    fn emergency_works_without_registration_even_for_unknown_imsi() {
        let mut core = core();
        let call = Payload::EmergencyCall {
            location: GeoPoint::new(0.0, 0.0),
        };
        let reply = core.handle(frame(imsi(999), call, 1, 10.0)).unwrap();
        assert!(matches!(reply, CoreReply::EmergencyConnected { .. }));
    }

    #[test]
    fn serving_satellite_change_reports_path_switch_without_reauth() {
        let mut core = core();
        attach(&mut core, imsi(1), 1);
        let first = core.handle(frame(imsi(1), sms("a"), 1, 10.0)).unwrap();
        assert_eq!(
            first,
            CoreReply::Delivered {
                receipt: 1,
                path_switched_from: None
            }
        );
        let second = core.handle(frame(imsi(1), sms("b"), 2, 10.0)).unwrap();
        assert_eq!(
            second,
            CoreReply::Delivered {
                receipt: 2,
                path_switched_from: Some(SatId(1))
            }
        );
        // The context now points at LEO-2, so the next message reports no switch.
        let third = core.handle(frame(imsi(1), sms("c"), 2, 10.0)).unwrap();
        assert!(matches!(
            third,
            CoreReply::Delivered {
                path_switched_from: None,
                ..
            }
        ));
    }

    #[test]
    fn emergency_text_works_without_registration() {
        let mut core = core();
        let text = Payload::EmergencyText {
            location: GeoPoint::new(0.0, 0.0),
            body: "help".into(),
        };
        let reply = core.handle(frame(imsi(999), text, 1, 10.0)).unwrap();
        assert!(matches!(reply, CoreReply::Delivered { receipt: 1, .. }));
    }

    #[test]
    fn path_switch_persists_even_when_the_service_refuses() {
        let mut core = core();
        attach(&mut core, imsi(1), 1);
        // Over-length SMS via LEO-2: the service refuses, but the phone has moved.
        let err = core
            .handle(frame(imsi(1), sms(&"a".repeat(200)), 2, 10.0))
            .unwrap_err();
        assert!(matches!(err, CoreError::Service { .. }));
        let ok = core.handle(frame(imsi(1), sms("hi"), 2, 10.0)).unwrap();
        assert_eq!(
            ok,
            CoreReply::Delivered {
                receipt: 1,
                path_switched_from: None
            }
        );
    }

    #[test]
    fn service_error_keeps_the_concrete_error_as_source() {
        let mut core = core();
        attach(&mut core, imsi(1), 1);
        let err = core
            .handle(frame(imsi(1), sms(&"a".repeat(200)), 1, 10.0))
            .unwrap_err();
        assert!(matches!(
            err,
            CoreError::Service {
                kind: ServiceKind::Sms,
                ..
            }
        ));
        let source = std::error::Error::source(&err).expect("Service has a source");
        assert_eq!(
            source.downcast_ref::<SmsError>(),
            Some(&SmsError::TooLong { len: 200, max: 160 })
        );
    }

    #[test]
    fn missing_service_is_reported() {
        let mut core = core();
        core.services.remove(&ServiceKind::Emergency);
        let call = Payload::EmergencyCall {
            location: GeoPoint::new(0.0, 0.0),
        };
        let err = core.handle(frame(imsi(1), call, 1, 10.0)).unwrap_err();
        assert!(matches!(err, CoreError::NoService(ServiceKind::Emergency)));
    }
}
