//! Data that travels over the uplink: what the phone sends and what the core replies.

use crate::geo::GeoPoint;
use crate::ids::{Imsi, SatId};
use crate::radio::LinkReport;
use crate::services::ServiceKind;
use std::fmt;

/// The content of an uplink burst.
#[derive(Debug, Clone, PartialEq)]
pub enum Payload {
    /// First step of registering with the network.
    AttachRequest,
    /// The phone's answer to the network's authentication challenge.
    AuthResponse {
        /// Response computed from the SIM key and the challenge.
        res: u64,
    },
    /// A text message.
    Sms {
        /// Recipient.
        to: String,
        /// Message text.
        body: String,
    },
    /// A voice emergency call.
    EmergencyCall {
        /// Where the caller is.
        location: GeoPoint,
    },
    /// A text-only emergency message (needs far less SNR than voice).
    EmergencyText {
        /// Where the sender is.
        location: GeoPoint,
        /// Message text.
        body: String,
    },
}

impl Payload {
    /// Which core service handles this payload; `None` for attach and authentication.
    pub fn service_kind(&self) -> Option<ServiceKind> {
        match self {
            Payload::AttachRequest | Payload::AuthResponse { .. } => None,
            Payload::Sms { .. } => Some(ServiceKind::Sms),
            Payload::EmergencyCall { .. } | Payload::EmergencyText { .. } => {
                Some(ServiceKind::Emergency)
            }
        }
    }

    /// True for the payloads that are allowed without registration.
    pub fn is_emergency(&self) -> bool {
        matches!(
            self,
            Payload::EmergencyCall { .. } | Payload::EmergencyText { .. }
        )
    }

    /// Short name for timeline output.
    pub fn label(&self) -> &'static str {
        match self {
            Payload::AttachRequest => "attach",
            Payload::AuthResponse { .. } => "auth response",
            Payload::Sms { .. } => "SMS",
            Payload::EmergencyCall { .. } => "emergency call",
            Payload::EmergencyText { .. } => "emergency text",
        }
    }
}

/// What the core network answers.
#[derive(Debug, Clone, PartialEq)]
pub enum CoreReply {
    /// Authentication challenge for the phone to answer.
    Challenge {
        /// Random number the phone must combine with its key.
        rand: u64,
    },
    /// The phone is now registered.
    Registered,
    /// A message was accepted.
    Delivered {
        /// Receipt number issued by the service.
        receipt: u32,
        /// Previous serving satellite, if the phone moved to a new one.
        path_switched_from: Option<SatId>,
    },
    /// An emergency call was connected.
    EmergencyConnected {
        /// The emergency answering point that took the call.
        psap: &'static str,
    },
}

impl fmt::Display for CoreReply {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CoreReply::Challenge { rand } => write!(f, "challenge {rand:#x}"),
            CoreReply::Registered => write!(f, "registered"),
            CoreReply::Delivered {
                receipt,
                path_switched_from,
            } => {
                write!(f, "delivered, receipt #{receipt}")?;
                if let Some(old) = path_switched_from {
                    write!(f, " (path switched from {old})")?;
                }
                Ok(())
            }
            CoreReply::EmergencyConnected { psap } => write!(f, "emergency connected to {psap}"),
        }
    }
}

/// What the phone transmits: a payload plus the physical-layer settings it chose.
#[derive(Debug, Clone, PartialEq)]
pub struct UplinkBurst {
    /// Who is sending.
    pub imsi: Imsi,
    /// What is being sent.
    pub payload: Payload,
    /// Timing advance the phone applied, seconds.
    pub timing_advance_s: f64,
    /// Frequency offset the phone applied to pre-compensate Doppler, Hz.
    pub freq_offset_hz: f64,
    /// Transmit power, dBW.
    pub eirp_dbw: f64,
}

/// A burst that the satellite received and forwarded, together with how the link looked.
#[derive(Debug, Clone, PartialEq)]
pub struct RelayedFrame {
    /// Who sent it.
    pub imsi: Imsi,
    /// The decoded content.
    pub payload: Payload,
    /// Measurements of the link it arrived on.
    pub link: LinkReport,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn here() -> GeoPoint {
        GeoPoint::new(0.0, 0.0)
    }

    #[test]
    fn service_kind_maps_payloads() {
        let sms = Payload::Sms {
            to: "x".into(),
            body: "y".into(),
        };
        assert_eq!(sms.service_kind(), Some(ServiceKind::Sms));
        assert_eq!(
            Payload::EmergencyCall { location: here() }.service_kind(),
            Some(ServiceKind::Emergency)
        );
        assert_eq!(Payload::AttachRequest.service_kind(), None);
        assert_eq!(Payload::AuthResponse { res: 1 }.service_kind(), None);
    }

    #[test]
    fn only_emergency_payloads_are_emergencies() {
        assert!(Payload::EmergencyCall { location: here() }.is_emergency());
        assert!(
            Payload::EmergencyText {
                location: here(),
                body: String::new()
            }
            .is_emergency()
        );
        assert!(!Payload::AttachRequest.is_emergency());
    }

    #[test]
    fn labels_are_short_names() {
        assert_eq!(Payload::AttachRequest.label(), "attach");
        assert_eq!(
            Payload::EmergencyCall { location: here() }.label(),
            "emergency call"
        );
    }

    #[test]
    fn core_reply_display() {
        let plain = CoreReply::Delivered {
            receipt: 1,
            path_switched_from: None,
        };
        assert_eq!(plain.to_string(), "delivered, receipt #1");
        let switched = CoreReply::Delivered {
            receipt: 1,
            path_switched_from: Some(SatId(1)),
        };
        assert_eq!(
            switched.to_string(),
            "delivered, receipt #1 (path switched from LEO-1)"
        );
        assert_eq!(CoreReply::Registered.to_string(), "registered");
    }
}
