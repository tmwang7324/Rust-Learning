# Standards (read by the Standards review axis)

- Edition 2024. `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` clean.
- Library errors are a `thiserror` enum; no `anyhow` in the library. A binary, if added, may use `anyhow` with `.context(...)`.
- An error variant with a `#[source]`/`#[from]` must not repeat the source's message in its own `#[error]` text (`{:#}` would print it twice).
- No `unwrap`/`expect`/indexing that can panic in library code outside tests, unless the invariant is documented in a comment right there.
- Doc comment on every public item. Comments explain why, not what.
- This is a learning crate: prefer the plainer idiom over the clever one when both are equally correct.
