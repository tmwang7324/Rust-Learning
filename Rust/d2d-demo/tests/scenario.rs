//! End-to-end tests: the 12-event scenario (SPEC section 8) through the library and the binary.

use d2d_demo::error::{CoreError, LinkError, NetworkError};
use d2d_demo::ids::SatId;
use d2d_demo::messages::CoreReply;
use d2d_demo::network::Delivery;
use d2d_demo::scenario::{self, Action, Event, World};
use d2d_demo::services::{EmergencyError, SmsError};
use std::process::Command;

/// Runs the event at 1-based position `n` of the scenario list.
fn run(world: &mut World, events: &[Event], n: usize) -> Result<Delivery, NetworkError> {
    world.run_event(&events[n - 1])
}

/// The concrete service error behind a `CoreError::Service`, if that is what `err` is.
fn service_error<E: std::error::Error + 'static>(err: &NetworkError) -> Option<&E> {
    match err {
        NetworkError::Core(CoreError::Service { source, .. }) => source.downcast_ref::<E>(),
        _ => None,
    }
}

#[test]
fn scenario_outcomes_match_spec() {
    let mut world = scenario::build().unwrap();
    let events = scenario::events();
    assert_eq!(events.len(), 12);

    // 1: farm attaches via LEO-1.
    let d = run(&mut world, &events, 1).unwrap();
    assert_eq!(d.reply, CoreReply::Registered);
    assert_eq!(d.link.sat, SatId(1));
    // 2: cabin attaches; trees leave a link that is weak but good enough for text.
    let d = run(&mut world, &events, 2).unwrap();
    assert_eq!(d.reply, CoreReply::Registered);
    assert!(d.link.snr_db < 0.0);
    // 3: stranger has no subscription.
    let err = run(&mut world, &events, 3).unwrap_err();
    assert!(matches!(
        err,
        NetworkError::Core(CoreError::UnknownSubscriber(_))
    ));
    // 4: first SMS, receipt 1, same satellite so no path switch.
    let d = run(&mut world, &events, 4).unwrap();
    assert!(matches!(
        d.reply,
        CoreReply::Delivered {
            receipt: 1,
            path_switched_from: None
        }
    ));
    // 5: cabin voice call is refused by the emergency service.
    let err = run(&mut world, &events, 5).unwrap_err();
    assert!(matches!(
        service_error::<EmergencyError>(&err),
        Some(EmergencyError::VoiceNotSupported { .. })
    ));
    // 6: stranger gets limited-service emergency without registration.
    let d = run(&mut world, &events, 6).unwrap();
    assert!(matches!(d.reply, CoreReply::EmergencyConnected { .. }));
    // 7: 200-character SMS is too long.
    let err = run(&mut world, &events, 7).unwrap_err();
    assert_eq!(
        service_error::<SmsError>(&err),
        Some(&SmsError::TooLong { len: 200, max: 160 })
    );
    // 8: hiker's radio link works but the hiker never attached.
    let err = run(&mut world, &events, 8).unwrap_err();
    assert!(matches!(
        err,
        NetworkError::Core(CoreError::NotRegistered(_))
    ));
    // 9 and 10: no satellite for Lisbon, and a coverage gap for farm.
    for n in [9, 10] {
        let err = run(&mut world, &events, n).unwrap_err();
        assert!(
            matches!(err, NetworkError::Link(LinkError::NoSatelliteInView { .. })),
            "event {n}: {err:?}"
        );
    }
    // 11: farm on LEO-2, path switched without re-authentication.
    let d = run(&mut world, &events, 11).unwrap();
    assert_eq!(d.link.sat, SatId(2));
    assert!(matches!(
        d.reply,
        CoreReply::Delivered {
            receipt: 2,
            path_switched_from: Some(SatId(1))
        }
    ));
    // 12: cabin follows.
    let d = run(&mut world, &events, 12).unwrap();
    assert!(matches!(
        d.reply,
        CoreReply::Delivered {
            receipt: 3,
            path_switched_from: Some(SatId(1))
        }
    ));
}

#[test]
fn emergency_text_fallback_succeeds() {
    let mut world = scenario::build().unwrap();
    // The cabin is not attached here on purpose: emergency service needs no registration.
    let event = Event {
        t_s: 70.0,
        phone: "cabin",
        action: Action::EmergencyText { body: "help" },
    };
    let d = world.run_event(&event).unwrap();
    assert!(matches!(
        d.reply,
        CoreReply::Delivered {
            receipt: 1,
            path_switched_from: None
        }
    ));
}

/// Runs the demo binary and returns its stdout.
fn run_binary() -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_d2d-demo"))
        .output()
        .unwrap();
    assert!(out.status.success(), "binary failed: {out:?}");
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn binary_prints_timeline() {
    let stdout = run_binary();
    let count = |pred: &dyn Fn(&str) -> bool| stdout.lines().filter(|l| pred(l)).count();
    assert_eq!(count(&|l| l.starts_with("t=")), 12);
    assert_eq!(count(&|l| l.contains("FALLBACK")), 1);
    assert_eq!(count(&|l| l.contains("-> OK")), 6);
    assert_eq!(count(&|l| l.contains("-> ERR")), 6);
}

#[test]
fn binary_is_deterministic() {
    assert_eq!(run_binary(), run_binary());
}
