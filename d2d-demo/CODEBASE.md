# CODEBASE: d2d-demo

Crate root: `Rust/d2d-demo` inside the `tmwang7324/Rust-Learning` repo. Branch `claude/stoic-hamilton-12g46v`.

## Commands (run from the crate root)
- Build: `cargo build`
- Test: `cargo test`
- Lint: `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`
- Run the scenario: `cargo run`

## Docs
- `docs/SPEC.md`: decided design; §6 = module APIs, §8 = scenario + expected numbers, §9 = test list, §11 = acceptance.
- `docs/TICKETS.md`: T1–T9, sequential.
- `docs/GRILL.md`: decisions with reasons and sources. `docs/BRIEF.md`: original brief.
- `docs/agents/standards.md`: Standards axis rules.

## Module → path (all built)
ids `src/ids.rs`, geo `src/geo.rs`, orbit `src/orbit.rs`, radio `src/radio.rs`, messages `src/messages.rs`,
satellite `src/satellite.rs`, ground `src/ground.rs`, phone `src/phone.rs`, services `src/services.rs`,
core network `src/core_network.rs` (not `core`: clashes with the built-in crate), errors `src/error.rs`,
network `src/network.rs`, scenario `src/scenario.rs`, binary `src/main.rs`, integration tests `tests/scenario.rs`.

## Test helpers and patterns
- `crate::test_util` in `src/lib.rs` (`#[cfg(test)] pub(crate)`): `assert_close(a, b, tol)`, `CELL_1`, `leo_1()`, `leo_2()` (scenario ephemerides), `sms(body)` (to "mum"), `sample_link(sat, snr_db)` (override with `..sample_link(..)`). Use these; don't hand-build new copies.
- `src/network.rs` tests: private helpers `satellites(&[ids])`, `network_with(ephemerides, satellites)`, `farm()`; a starting point for `scenario::build`.
- `src/satellite.rs` test module: private helpers `predicted()`, `satellite_with_plan(plan)`, `burst(eph, t, from, with_precomp)` hand-build an `UplinkBurst` from the predicted orbit. Copy the pattern for phone/network tests.
- Error-path tests at t = 110 s: 20 km ephemeris error ⇒ `TimingOutsideCp`; no Doppler pre-comp ⇒ `DopplerResidual` (SPEC §9).

## Module facts (layer 1, built)
- `src/orbit.rs` `CircularOrbit::new` rejects non-finite or ≤ 0 altitude (`InvalidAltitude`); `passing_over` returns `LatitudeNotReachable` for NaN too (zero inclination), via `is_finite()` because clippy rejects `!(x <= 1.0)`.
- `src/radio.rs` `geometry`: caller guarantees ground ≠ satellite position (slant range is a divisor). `LinkReport` Display prints `timing_residual_s.abs()` in µs.
- `src/satellite.rs` `relay_uplink`: checks run in order beam → SNR → timing → Doppler (test `checks_run_in_order_snr_before_doppler`).
- `src/ground.rs` `build_beam_plans`: one `PlanEntry` per 30 s slot per cell (not merged runs); a satellite with no entries has no map key (`Network::new` uses `remove(&id).unwrap_or_default()`). `ground::merge_runs` merges consecutive entries into runs for the header; `main` reads uploaded plans via `Network::satellites()` + `Satellite::plan()`. Slot valid only if elevation ≥ 25° at start AND end.
- `src/core_network.rs` `CoreNetwork::handle`: exhaustive match on all `Payload` variants (no wildcard). A wrong `AuthResponse` consumes the challenge (next one ⇒ `NoPendingChallenge`). Path-switch context update happens before the service runs and persists if the service errors. `services` is a lookup-only `HashMap` on purpose (GRILL Q20).
- `src/services.rs`: `ServiceKind` Display is "SMS" / "emergency" (error text: "no SMS service", "emergency service refused the request"). `EmergencyService` consumes a receipt only for `EmergencyText`, so the event-5 fallback text is receipt 1. `SmsService` checks empty recipient before length.
- `src/phone.rs`: hand-written `Debug` hides `sim_key`.
- `src/error.rs`: test `service_error_text_appears_once_in_the_chain` guards the no-repeated-source-text rule.
- clippy (Rust 1.97, edition 2024) flags nested `if let` + `if` as `collapsible_if`; use let-chains.
- `CoreReply` Display strings for `Challenge` / `EmergencyConnected` were chosen by the implementer (SPEC gives only `Delivered`).

- `src/scenario.rs`: pub `HORIZON_S`, `cells()`, `gateway()`, `EMERGENCY_FALLBACK_TEXT`; all provisioned phones share `SIM_KEY`; `stranger` is not provisioned.
- `src/main.rs`: helpers `print_ok`, `voice_refused`, `emergency_text_fallback`; `.context` only on `scenario::build()`; errors print with `{:#}`.
- `tests/scenario.rs`: local `assert_close` (integration tests can't see `crate::test_util`) and `service_error::<E>(&NetworkError)`; checks §8 numbers to ±0.5 and the merged plan lines.
- `cargo run` output is deterministic and pasted verbatim in README.md; re-paste it if output changes.

## Gotchas
- `target/` is gitignored at `Rust/d2d-demo/.gitignore`.
- The repo root `CLAUDE.md` is tutor mode; the user explicitly authorized Claude to write this crate.
