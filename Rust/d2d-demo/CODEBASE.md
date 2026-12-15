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

## Gotchas
- `target/` is gitignored at `Rust/d2d-demo/.gitignore`.
- The repo root `CLAUDE.md` is tutor mode; the user explicitly authorized Claude to write this crate.
