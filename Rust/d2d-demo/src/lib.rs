//! A small, deterministic direct-to-device (D2D) satellite simulation for learning Rust.

pub mod core_network;
pub mod error;
pub mod geo;
pub mod ground;
pub mod ids;
pub mod messages;
pub mod network;
pub mod orbit;
pub mod phone;
pub mod radio;
pub mod satellite;
pub mod scenario;
pub mod services;

/// Helpers shared by the unit tests of several modules (compiled only for `cargo test`).
#[cfg(test)]
pub(crate) mod test_util {
    /// Asserts `a` and `b` differ by at most `tol`, printing both values when they do not.
    #[track_caller]
    pub fn assert_close(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol, "{a} is not within {tol} of {b}");
    }
}
