# Kani proves everything except text-to-float conversion

Status: accepted (2026-12-27)

The parser is formally verified with Kani, not Lean, and the proofs cover everything except converting field text to `f64`. Kani proves: every field is sliced from exactly its CelesTrak columns (via the private two-phase `slice` → `RawTle` step), integer fields (Alpha-5 catalog number, epoch year, element set, rev number, ephemeris type, checksum) equal the number the text denotes, every `Ok` passed all checks, and nothing panics. Text-to-`f64` is a stated assumption (std's float parsing is correctly rounded) and is replaced by a `#[kani::stub]` stand-in inside proofs, because std's float algorithms are too large for Kani on symbolic input and Lean's `Float` is opaque. Fields stay `f64` rather than fixed-point integers, so there is no proven text round-trip; printing to stdout is also outside the proofs.

## Considered Options

- Fixed-point integer fields: would make a full parse/print round-trip provable, but rejected as unnecessary for this crate's goal.
- Lean (hand port or via Aeneas): stronger functional-correctness proofs, but a hand port verifies a copy rather than the Rust, and Aeneas likely lacks `f64` support (unverified). Parked as a possible later project on the integer code.
