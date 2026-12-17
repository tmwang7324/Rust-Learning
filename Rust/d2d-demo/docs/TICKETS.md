# D2D demo: tickets

Ordered; do them one after another. Each ticket ends green: `cargo build`, `cargo test`,
`cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`. Section numbers refer to `docs/SPEC.md`.
Keep to the size budget (SPEC §10). Doc comment on every public item.

---

## T1. Crate skeleton, ids, geo
**Goal.** Library + binary layout compiles; basic vector maths and identifiers exist.
**Files.** `src/lib.rs` (declare all modules; create the not-yet-written ones as empty files with a one-line `//!` doc), `src/main.rs` (stub `fn main() -> anyhow::Result<()> { Ok(()) }`), `src/ids.rs`, `src/geo.rs`, `src/error.rs` (only `ConfigError` for now).
**Spec.** §6.1–6.3, §6.12 (`ConfigError`).
**Acceptance.**
- `SatId(1)` prints `LEO-1`; `Imsi` prints 15 digits; `Imsi::new(1_000_000_000_000_000)` ⇒ `InvalidImsi`.
- geo tests from §9 pass (overhead elevation 90°, angle x/y = 90°, GeoPoint Display).
- `assert_close` helper exists (`#[cfg(test)] pub(crate) mod test_util` in `lib.rs`).
**Depends on.** —

## T2. Orbits and ephemeris
**Goal.** Circular orbit propagation, `passing_over`, along-track error, `Ephemeris`.
**Files.** `src/orbit.rs`, `src/error.rs` (`ConfigError` variants complete).
**Spec.** §6.4 (formulas included), §7.
**Acceptance.** orbit tests from §9: |r| = R+h, |v| = sqrt(μ/r), elevation 90 ± 1e-6 at `t_overhead`, `LatitudeNotReachable`, 150 m shift, period ≈ 5 730 s.
**Depends on.** T1.

## T3. Radio physics
**Goal.** Geometry (slant, elevation, range rate), Doppler, FSPL, noise, SNR, `RadioPath`, `LinkReport` + Display.
**Files.** `src/radio.rs`.
**Spec.** §6.5, §7 sanity table.
**Acceptance.** radio tests from §9 (152.83 dB, −141.28 dBW, 15.45 dB zenith SNR, Doppler sign, zenith range rate ≈ 0). `LinkReport` Display matches the example format in §6.5.
**Depends on.** T2.

## T4. Messages, LinkError, phased array, satellite relay
**Goal.** Uplink data types; satellite with truth/onboard orbits, plan upload, active beams, and `relay_uplink` with the four checks in order.
**Files.** `src/messages.rs`, `src/satellite.rs`, `src/ground.rs` (only `Cell` and `PlanEntry` for now), `src/error.rs` (`LinkError`), `src/services.rs` (only `ServiceKind`, needed by `Payload::service_kind`).
**Spec.** §6.6, §6.7, §6.8 (types only), §6.12.
**Acceptance.** satellite tests from §9, built with a hand-written one-entry plan and a hand-built `UplinkBurst` (no `Phone` yet): gain values, `in_beam`, happy path, `NotInBeam`, `SnrTooLow`, `TimingOutsideCp` (t = 110, 20 km error), `DopplerResidual` (t = 110, no pre-comp). `active_beams` returns `impl Iterator` without `+ '_`.
**Depends on.** T3.

## T5. Ground (NOC plan, gateway) and phone
**Goal.** Beam plan builder, gateway feeder check, phone satellite selection and burst preparation.
**Files.** `src/ground.rs`, `src/phone.rs`.
**Spec.** §6.8, §6.9, §8 (coverage windows).
**Acceptance.** ground and phone tests from §9: plan windows for cell-1 ([0,180) LEO-1, [330,570) LEO-2, none in [180,330)); slot validity uses start AND end; gateway `FeederLinkDown` at t = 400 for LEO-1; Lisbon ⇒ `NoSatelliteInView`; TA within 1 µs of truth. `Phone::answer_challenge` may temporarily call a local stub until T6 (remove it in T6).
**Depends on.** T4.

## T6. Services and core network
**Goal.** Pluggable services returning boxed errors; core with toy auth, registration, limited-service emergency, path switch.
**Files.** `src/services.rs`, `src/core_network.rs`, `src/error.rs` (`CoreError`), `src/phone.rs` (use `core_network::toy_auth`).
**Spec.** §6.10, §6.11 (rules table), §6.12.
**Acceptance.** services and core_network tests from §9, driven with hand-built `RelayedFrame`s (no radio). Includes the `Error::source` downcast to `SmsError`. Iterated maps are `BTreeMap`; RNG method is `next_u64`; services derive `Default`.
**Depends on.** T5.

## T7. Network wiring and error propagation
**Goal.** `Network::new` (build + upload plans), `uplink`, `attach`; `NetworkError`.
**Files.** `src/network.rs`, `src/error.rs` (`NetworkError`).
**Spec.** §6.12 (incl. "no repeated source text" rule), §6.13.
**Acceptance.** network tests from §9 (farm attach at t = 20 ⇒ Registered; unknown satellite in ephemerides ⇒ `UnknownSatellite`); error test: `{:#}` of `NetworkError::Core(NotRegistered)` contains "not registered" exactly once. Doc comment on `uplink` explains where the satellite borrow ends before `self.core` is borrowed mutably.
**Depends on.** T6.

## T8. Scenario and timeline binary
**Goal.** The 12-event scenario and the printed timeline with anyhow context and the emergency-text fallback.
**Files.** `src/scenario.rs`, `src/main.rs`, `tests/scenario.rs`.
**Spec.** §6.14, §6.15, §8, §9 (integration tests).
**Acceptance.**
- All four integration tests pass (per-event outcomes, fallback, binary output counts: 12 `t=` lines, 6 `-> OK`, 6 `-> ERR`, 1 `FALLBACK`; deterministic stdout).
- Fallback is detected with `err.chain().find_map(|e| e.downcast_ref::<EmergencyError>())`.
- `cargo run` output eyeballed against §8 numbers (±0.5 dB, ±0.5 kHz). If a number is off by more, find the bug; do not edit the spec table to match.
**Depends on.** T7.

## T9. README and final polish
**Goal.** A learner can read the README, map modules to the real world, and pick an exercise.
**Files.** `README.md` (crate root), small doc fixes anywhere.
**Spec.** §3, §11 item 7; source list from `docs/GRILL.md`.
**Acceptance.**
- README has: one-paragraph purpose, ASCII architecture (SPEC §4), module ↔ real-world table, simplifications, "where borrowck bites" (GRILL Q19 a–c), error-layering explanation (GRILL Q16–Q18), sources, Extend-it exercises.
- Full SPEC §11 acceptance list passes; `wc -l src/*.rs` within budget (report the number).
**Depends on.** T8.
