# Standards (read by the Standards review axis)

- Edition 2024. `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` clean.
- Library code: errors are `thiserror` enums; no `anyhow` in the library. The binary (`main.rs`, `scenario.rs` print layer) uses `anyhow` with `.context(...)`.
- Core-network services return `Box<dyn std::error::Error + Send + Sync + 'static>` (the spec's `ServiceError`); this boxing is intentional, not a finding.
- An error variant with a `#[source]`/`#[from]` must not repeat the source's message in its own `#[error]` text (`{:#}` would print it twice).
- No `unwrap`/`expect` in library code outside tests, unless the invariant is documented in a comment right there.
- Deterministic output: iterate `BTreeMap`/`Vec`, never `HashMap`, when order reaches stdout.
- Doc comment on every public item. Comments explain why, not what.
- This is a learning crate: prefer the plainer idiom over the clever one when both are equally correct.
- Toy auth is labelled as not real cryptography; never present it as secure.
