//! Pluggable core-network services (the `Service` trait and implementations come in T6).

/// The kinds of service the core network can offer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ServiceKind {
    /// Short text messages.
    Sms,
    /// Emergency calls and emergency texts.
    Emergency,
}
