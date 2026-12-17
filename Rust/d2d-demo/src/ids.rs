//! Identifiers.

use crate::error::ConfigError;
use std::fmt;

/// Identifies one satellite of the constellation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SatId(pub u8);

impl fmt::Display for SatId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "LEO-{}", self.0)
    }
}

/// A subscriber identity (IMSI). The field is private so every value is known to fit in 15 digits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Imsi(u64);

impl Imsi {
    /// Largest value with 15 decimal digits.
    pub const MAX: u64 = 999_999_999_999_999;

    /// Validates `digits` and wraps it; more than 15 digits is a configuration error.
    pub fn new(digits: u64) -> Result<Self, ConfigError> {
        if digits > Self::MAX {
            Err(ConfigError::InvalidImsi(digits))
        } else {
            Ok(Self(digits))
        }
    }

    /// The numeric value of the IMSI.
    pub fn value(self) -> u64 {
        self.0
    }
}

impl fmt::Display for Imsi {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Zero-padded so an IMSI always prints as exactly 15 digits.
        write!(f, "{:015}", self.0)
    }
}

/// Identifies one coverage cell on the ground.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CellId(pub u16);

impl fmt::Display for CellId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "cell-{}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sat_id_displays_as_leo_n() {
        assert_eq!(SatId(1).to_string(), "LEO-1");
    }

    #[test]
    fn imsi_displays_15_digits() {
        assert_eq!(Imsi::new(1).unwrap().to_string(), "000000000000001");
    }

    #[test]
    fn imsi_rejects_sixteen_digits() {
        let err = Imsi::new(1_000_000_000_000_000).unwrap_err();
        assert!(matches!(err, ConfigError::InvalidImsi(_)));
        assert!(Imsi::new(Imsi::MAX).is_ok());
    }

    #[test]
    fn cell_id_displays_as_cell_n() {
        assert_eq!(CellId(1).to_string(), "cell-1");
    }
}
