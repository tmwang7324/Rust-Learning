//! Runs the scenario and prints the timeline. The binary is the only place that uses `anyhow`:
//! it adds context to errors and digs concrete error types out of the chain.

use anyhow::Context;
use d2d_demo::ground::{build_beam_plans, merge_runs};
use d2d_demo::network::Delivery;
use d2d_demo::scenario::{self, Action, EMERGENCY_FALLBACK_TEXT, Event, World};
use d2d_demo::services::EmergencyError;

fn main() -> anyhow::Result<()> {
    let mut world = scenario::build().context("building the demo world")?;
    print_header(&world);
    for event in scenario::events() {
        run_and_print(&mut world, &event);
    }
    Ok(())
}

/// Prints the satellites, cells, gateway and the beam plan with consecutive slots merged.
fn print_header(world: &World) {
    println!("D2D demo: phone -> satellite -> gateway -> core network (toy model)");
    println!("Satellites:");
    for eph in world.network.ephemerides() {
        println!(
            "  {} at {:.0} km, period {:.0} s",
            eph.sat,
            eph.orbit.altitude_m() / 1e3,
            eph.orbit.period_s()
        );
    }
    println!("Cells:");
    for cell in scenario::cells() {
        println!("  {} {} at {}", cell.id, cell.name, cell.center);
    }
    let gateway = scenario::gateway();
    println!("Gateway: {} at {}", gateway.name, gateway.location);
    println!("Beam plan:");
    // Recomputed: `Network` keeps its satellites (and the plans uploaded to them) private.
    let plans = build_beam_plans(
        &scenario::cells(),
        world.network.ephemerides(),
        scenario::HORIZON_S,
    );
    // The planner emits one entry per 30 s slot; join neighbours that continue the same run.
    for (sat, entries) in &plans {
        for run in merge_runs(entries) {
            println!(
                "  {sat} {} {:.0}–{:.0} s (beam {})",
                run.cell, run.start_s, run.end_s, run.beam_id
            );
        }
    }
    println!();
}

/// Short name of an action for the timeline.
fn action_label(action: &Action) -> &'static str {
    match action {
        Action::Attach => "attach",
        Action::Sms { .. } => "SMS",
        Action::EmergencyCall => "emergency call",
        Action::EmergencyText { .. } => "emergency text",
    }
}

/// Prints the success part of a timeline line.
fn print_ok(delivery: &Delivery) {
    println!("OK {} | {}", delivery.reply, delivery.link);
}

/// Runs one event and prints its line. Errors never abort the run.
fn run_and_print(world: &mut World, event: &Event) {
    print!(
        "t={}s {} {} -> ",
        event.t_s,
        event.phone,
        action_label(&event.action)
    );
    match world.run_event(event) {
        Ok(delivery) => print_ok(&delivery),
        Err(err) => {
            // No `.context` here: the `t=... phone action` prefix already says what was attempted.
            let err = anyhow::Error::from(err);
            println!("ERR {err:#}");
            if matches!(event.action, Action::EmergencyCall) && voice_refused(&err) {
                emergency_text_fallback(world, event);
            }
        }
    }
}

/// True if the error chain contains `EmergencyError::VoiceNotSupported`. The emergency service's
/// error is boxed inside `CoreError`, but it is still a link in the chain, so we find it by type.
fn voice_refused(err: &anyhow::Error) -> bool {
    err.chain()
        .find_map(|e| e.downcast_ref::<EmergencyError>())
        .is_some_and(|e| matches!(e, EmergencyError::VoiceNotSupported { .. }))
}

/// Retries a refused emergency call as a text at the same time; text needs far less SNR.
fn emergency_text_fallback(world: &mut World, call: &Event) {
    let text = Event {
        t_s: call.t_s,
        phone: call.phone,
        action: Action::EmergencyText {
            body: EMERGENCY_FALLBACK_TEXT,
        },
    };
    print!("   -> FALLBACK emergency text: ");
    match world.run_event(&text) {
        Ok(delivery) => print_ok(&delivery),
        Err(err) => println!("ERR {:#}", anyhow::Error::from(err)),
    }
}
