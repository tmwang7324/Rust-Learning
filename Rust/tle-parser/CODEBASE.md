# CODEBASE: tle-parser

Crate root: `Rust/tle-parser` inside the `tmwang7324/Rust-Learning` repo. Branch `claude/gifted-johnson-0eb44x`.

## Commands (run from the crate root)
- Build: `cargo build`
- Test: `cargo test`
- Lint: `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`
- CI: `.github/workflows/ci.yml` at the repo root runs fmt, clippy and test here (never run yet).

## Docs
- `CONTEXT.md`: glossary (TLE, Line 1/2, field, column range, checksum).
- `docs/agents/standards.md`: Standards axis rules. `docs/agents/issue-tracker.md`: local tickets in `.scratch/`.

## Module → path
- `src/lib.rs`: still the `cargo new` stub (`add`); replaced by the first ticket.

## Reference
- Format spec: https://celestrak.org/NORAD/documentation/tle-fmt.php
- Sample (ISS, 2008): line 1 `1 25544U 98067A   08264.51782528 -.00002182  00000-0 -11606-4 0  2927`, line 2 `2 25544  51.6416 247.4627 0006703 130.5360 325.0288 15.72125391563537`.
