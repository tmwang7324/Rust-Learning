//! Runs the scenario and prints the timeline. The binary is the only place that uses `anyhow`:
//! it adds context to errors and digs concrete error types out of the chain.

use anyhow::Context;
use d2d_demo::ground::{PlanEntry, build_beam_plans};
use d2d_demo::scenario::{self, Action, Event, World};
use d2d_demo::services::EmergencyError;

fn main() -> anyhow::Result<()> {
    let mut world = scenario::build().context("building scenario")?;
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

/// Joins entries for the same cell and beam that touch end to start.
fn merge_runs(entries: &[PlanEntry]) -> Vec<PlanEntry> {
    let mut runs: Vec<PlanEntry> = Vec::new();
    for entry in entries {
        let joined = runs.iter_mut().find(|run| {
            run.cell == entry.cell && run.beam_id == entry.beam_id && run.end_s == entry.start_s
        });
        match joined {
            Some(run) => run.end_s = entry.end_s,
            None => runs.push(*entry),
        }
    }
    runs.sort_by(|a, b| a.start_s.total_cmp(&b.start_s));
    runs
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

/// Runs one event and prints its line. Errors never abort the run.
fn run_and_print(world: &mut World, event: &Event) {
    print!(
        "t={}s {} {} -> ",
        event.t_s,
        event.phone,
        action_label(&event.action)
    );
    let err = match world.run_event(event) {
        Ok(delivery) => {
            println!("OK {} | {}", delivery.reply, delivery.link);
            return;
        }
        Err(err) => anyhow::Error::new(err).context("request failed"),
    };
    println!("ERR {err:#}");

    // The emergency service's error type is hidden behind Box<dyn Error> inside CoreError, but
    // it is still a link in the chain, so we can find it by type.
    let voice_refused = err
        .chain()
        .find_map(|e| e.downcast_ref::<EmergencyError>())
        .is_some_and(|e| matches!(e, EmergencyError::VoiceNotSupported { .. }));
    if matches!(event.action, Action::EmergencyCall) && voice_refused {
        let text = Event {
            t_s: event.t_s,
            phone: event.phone,
            action: Action::EmergencyText {
                body: "Emergency: voice link too weak, sending text",
            },
        };
        match world.run_event(&text) {
            Ok(d) => println!("   -> FALLBACK emergency text: OK {} | {}", d.reply, d.link),
            Err(e) => println!("   -> FALLBACK emergency text: failed: {e}"),
        }
    }
}
