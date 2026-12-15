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

## Module → path (planned, from SPEC §6)
ids `src/ids.rs`, geo `src/geo.rs`, orbit `src/orbit.rs`, radio `src/radio.rs`, messages `src/messages.rs`,
satellite `src/satellite.rs`, ground `src/ground.rs`, phone `src/phone.rs`, services `src/services.rs`,
core network `src/core_network.rs` (not `core`: clashes with the built-in crate), errors `src/error.rs`,
network `src/network.rs`, scenario `src/scenario.rs`, binary `src/main.rs`, integration tests `tests/scenario.rs`.

## Test helpers and patterns
- `crate::test_util::assert_close(a, b, tol)` in `src/lib.rs` (`#[cfg(test)] pub(crate)`); import with `use crate::test_util::assert_close;`.
- `src/satellite.rs` test module: private helpers `predicted()`, `satellite_with_plan(plan)`, `burst(eph, t, from, with_precomp)` hand-build an `UplinkBurst` from the predicted orbit. Copy the pattern for phone/network tests.
- Error-path tests at t = 110 s: 20 km ephemeris error ⇒ `TimingOutsideCp`; no Doppler pre-comp ⇒ `DopplerResidual` (SPEC §9).

## Module facts (layer 1, built)
- `src/orbit.rs` `CircularOrbit::new` rejects non-finite or ≤ 0 altitude (`InvalidAltitude`); `passing_over` returns `LatitudeNotReachable` for NaN too (zero inclination), via `is_finite()` because clippy rejects `!(x <= 1.0)`.
- `src/radio.rs` `geometry`: caller guarantees ground ≠ satellite position (slant range is a divisor). `LinkReport` Display prints `timing_residual_s.abs()` in µs.
- `src/satellite.rs` `relay_uplink`: checks run in order beam → SNR → timing → Doppler (test `checks_run_in_order_snr_before_doppler`).
- `src/ground.rs` holds only `SLOT_S`, `Cell`, `PlanEntry::is_active` after layer 1; T5 adds `build_beam_plans` and `Gateway`.
- `src/services.rs` holds only `ServiceKind` after layer 1; T6 adds the rest.
- `CoreReply` Display strings for `Challenge` / `EmergencyConnected` were chosen by the implementer (SPEC gives only `Delivered`).

## Gotchas
- `target/` is gitignored at `Rust/d2d-demo/.gitignore`.
- The repo root `CLAUDE.md` is tutor mode; the user explicitly authorized Claude to write this crate.
