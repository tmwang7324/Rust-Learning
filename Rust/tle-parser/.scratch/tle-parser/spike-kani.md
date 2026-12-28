# Spike: can Kani finish the tle-parser proofs?

Status: done (2026-12-27). Throwaway crate: `kani-spike/` next to this file (experimental, not production code). Kani 0.69.0, CBMC 6.11.0, Linux cloud container.

| Harness | Input | Result |
|---|---|---|
| checksum is a digit | symbolic length 0–69, ASCII | proved, 41 s |
| Alpha-5 never panics, `Ok` ≤ 339999 | 5 symbolic bytes | proved, 0.8 s |
| column map (`slice` reads exact columns) | two 69-byte ASCII lines | proved, 2 min 18 s |
| whole `parse`, f64 stubbed | two lines, length 0–70 | timeout at 9 min |
| whole `parse`, f64 + checksum + Alpha-5 stubbed | two 69-byte lines | timeout at 5 min |

## Run it locally
```sh
cargo install --locked kani-verifier && cargo kani setup   # once
cd Rust/tle-parser/.scratch/tle-parser/kani-spike
cargo kani --harness checksum_is_a_digit                    # ~40 s
cargo kani --harness alpha5_never_panics_and_is_bounded     # ~1 s
cargo kani --harness slice_reads_exact_columns              # ~2-3 min
cargo kani -Z stubbing --harness parse_69_compositional     # times out (>5 min)
```

## Lessons
- Harnesses must not call std `str::from_utf8` / `is_ascii` on symbolic bytes (word-at-a-time code; timed out at 9–10 min). Assume `b < 128` per byte and use `from_utf8_unchecked`.
- Every harness needs `#[kani::unwind(N)]`.
- Suspected cost in whole-`parse`: unicode-aware `str::trim` / `trim_matches` on symbolic text (unverified).

## Verdict
Tiers 1, 2 and the column map are practical (all under 3 min). A single whole-`parse` proof is not. Prove instead per piece: each field converter on its own fixed-width slice, the range checks as one small function, and "parse ⇒ valid" by composition (stub the already-proven pieces). Use a byte-level ASCII trim in proven code instead of `str::trim`.
