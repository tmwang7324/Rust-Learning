//! Pluggable core-network services: a `Service` trait plus the SMS and emergency services.

use crate::ids::{Imsi, SatId};
use crate::messages::{CoreReply, Payload};
use crate::radio::{LinkReport, MIN_SNR_VOICE_DB};

/// The error type services return. Boxing lets every service bring its own error enum without the
/// core knowing them all; callers can still recover the concrete type with `downcast_ref`.
pub type ServiceError = Box<dyn std::error::Error + Send + Sync>;

/// The kinds of service the core network can offer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ServiceKind {
    /// Short text messages.
    Sms,
    /// Emergency calls and emergency texts.
    Emergency,
}

/// What the core tells a service about the request it is handling.
#[derive(Debug, Clone, PartialEq)]
pub struct ServiceContext {
    /// Who is asking.
    pub imsi: Imsi,
    /// Whether the subscriber completed authentication.
    pub registered: bool,
    /// How the uplink looked (a service may decide on SNR, for example).
    pub link: LinkReport,
    /// Set when this request arrived via a new satellite; the service echoes it in its reply.
    pub path_switched_from: Option<SatId>,
}

/// A service the core network can dispatch a payload to.
pub trait Service {
    /// Handles one payload. Errors are boxed so each service can use its own error type.
    fn handle(
        &mut self,
        ctx: &ServiceContext,
        payload: &Payload,
    ) -> Result<CoreReply, ServiceError>;
}

/// Longest message the SMS service accepts, in characters.
pub const SMS_MAX_CHARS: usize = 160;

/// Why the SMS service refused a message.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum SmsError {
    /// The body is over `SMS_MAX_CHARS` characters.
    #[error("message is {len} characters, limit is {max}")]
    TooLong {
        /// Characters in the rejected body.
        len: usize,
        /// The limit.
        max: usize,
    },
    /// The recipient field is empty.
    #[error("no recipient")]
    NoRecipient,
}

/// Why the emergency service refused a request.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum EmergencyError {
    /// The link is too weak for a voice call; a text message may still get through.
    #[error("voice needs {required_db:.1} dB SNR, link has {snr_db:.1} dB")]
    VoiceNotSupported {
        /// SNR of the link, dB.
        snr_db: f64,
        /// SNR that voice needs, dB.
        required_db: f64,
    },
}

/// Delivers text messages. `Default` gives receipt counter 0, so the first receipt is 1.
#[derive(Debug, Default)]
pub struct SmsService {
    next_receipt: u32,
}

/// Handles emergency calls and texts.
#[derive(Debug, Default)]
pub struct EmergencyService {
    next_receipt: u32,
}

/// Hands out the next receipt number. Called only on success, so failures do not use one.
fn take_receipt(counter: &mut u32) -> u32 {
    *counter += 1;
    *counter
}

impl Service for SmsService {
    fn handle(
        &mut self,
        ctx: &ServiceContext,
        payload: &Payload,
    ) -> Result<CoreReply, ServiceError> {
        let Payload::Sms { to, body } = payload else {
            return Err("unsupported payload".into());
        };
        if to.is_empty() {
            return Err(SmsError::NoRecipient.into());
        }
        // `chars()` not `len()`: SMS limits count characters, and `len` counts UTF-8 bytes.
        let len = body.chars().count();
        if len > SMS_MAX_CHARS {
            return Err(SmsError::TooLong {
                len,
                max: SMS_MAX_CHARS,
            }
            .into());
        }
        Ok(CoreReply::Delivered {
            receipt: take_receipt(&mut self.next_receipt),
            path_switched_from: ctx.path_switched_from,
        })
    }
}

impl Service for EmergencyService {
    fn handle(
        &mut self,
        ctx: &ServiceContext,
        payload: &Payload,
    ) -> Result<CoreReply, ServiceError> {
        match payload {
            Payload::EmergencyCall { .. } if ctx.link.snr_db >= MIN_SNR_VOICE_DB => {
                Ok(CoreReply::EmergencyConnected { psap: "PSAP (toy)" })
            }
            Payload::EmergencyCall { .. } => Err(EmergencyError::VoiceNotSupported {
                snr_db: ctx.link.snr_db,
                required_db: MIN_SNR_VOICE_DB,
            }
            .into()),
            Payload::EmergencyText { .. } => Ok(CoreReply::Delivered {
                receipt: take_receipt(&mut self.next_receipt),
                path_switched_from: ctx.path_switched_from,
            }),
            _ => Err("unsupported payload".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::GeoPoint;
    use crate::ids::CellId;

    fn ctx_with_snr(snr_db: f64) -> ServiceContext {
        ServiceContext {
            imsi: Imsi::new(1).unwrap(),
            registered: true,
            link: LinkReport {
                sat: SatId(1),
                beam_id: 0,
                cell: CellId(1),
                elevation_deg: 60.0,
                slant_range_m: 600_000.0,
                snr_db,
                doppler_hz: 0.0,
                doppler_residual_hz: 0.0,
                timing_residual_s: 0.0,
                service_delay_s: 0.002,
                feeder_delay_s: 0.002,
            },
            path_switched_from: None,
        }
    }

    fn sms(to: &str, body: &str) -> Payload {
        Payload::Sms {
            to: to.into(),
            body: body.into(),
        }
    }

    fn here() -> GeoPoint {
        GeoPoint::new(38.9, -100.5)
    }

    #[test]
    fn sms_accepts_exactly_160_characters_and_numbers_receipts_from_one() {
        let mut svc = SmsService::default();
        let ctx = ctx_with_snr(10.0);
        let r1 = svc.handle(&ctx, &sms("mum", &"a".repeat(160))).unwrap();
        let r2 = svc.handle(&ctx, &sms("mum", "hi")).unwrap();
        assert!(matches!(r1, CoreReply::Delivered { receipt: 1, .. }));
        assert!(matches!(r2, CoreReply::Delivered { receipt: 2, .. }));
    }

    #[test]
    fn sms_161_characters_is_too_long_and_uses_no_receipt() {
        let mut svc = SmsService::default();
        let ctx = ctx_with_snr(10.0);
        let err = svc.handle(&ctx, &sms("mum", &"a".repeat(161))).unwrap_err();
        assert_eq!(
            err.downcast_ref::<SmsError>(),
            Some(&SmsError::TooLong { len: 161, max: 160 })
        );
        let ok = svc.handle(&ctx, &sms("mum", "hi")).unwrap();
        assert!(matches!(ok, CoreReply::Delivered { receipt: 1, .. }));
    }

    #[test]
    fn sms_counts_characters_not_bytes() {
        // 160 two-byte characters are 320 bytes but still one legal message.
        let mut svc = SmsService::default();
        assert!(
            svc.handle(&ctx_with_snr(10.0), &sms("mum", &"é".repeat(160)))
                .is_ok()
        );
    }

    #[test]
    fn sms_without_recipient_is_refused() {
        let mut svc = SmsService::default();
        let err = svc.handle(&ctx_with_snr(10.0), &sms("", "hi")).unwrap_err();
        assert_eq!(err.downcast_ref::<SmsError>(), Some(&SmsError::NoRecipient));
    }

    #[test]
    fn sms_echoes_the_path_switch() {
        let mut svc = SmsService::default();
        let mut ctx = ctx_with_snr(10.0);
        ctx.path_switched_from = Some(SatId(1));
        let reply = svc.handle(&ctx, &sms("mum", "hi")).unwrap();
        assert_eq!(
            reply,
            CoreReply::Delivered {
                receipt: 1,
                path_switched_from: Some(SatId(1))
            }
        );
    }

    #[test]
    fn sms_rejects_other_payloads_with_a_plain_message() {
        let mut svc = SmsService::default();
        let err = svc
            .handle(&ctx_with_snr(10.0), &Payload::AttachRequest)
            .unwrap_err();
        assert_eq!(err.to_string(), "unsupported payload");
    }

    #[test]
    fn emergency_call_needs_voice_snr() {
        let mut svc = EmergencyService::default();
        let call = Payload::EmergencyCall { location: here() };
        let err = svc.handle(&ctx_with_snr(0.0), &call).unwrap_err();
        assert!(matches!(
            err.downcast_ref::<EmergencyError>(),
            Some(EmergencyError::VoiceNotSupported { .. })
        ));
        let ok = svc.handle(&ctx_with_snr(3.0), &call).unwrap();
        assert!(matches!(ok, CoreReply::EmergencyConnected { .. }));
    }

    #[test]
    fn emergency_text_works_at_low_snr() {
        let mut svc = EmergencyService::default();
        let text = Payload::EmergencyText {
            location: here(),
            body: "help".into(),
        };
        let reply = svc.handle(&ctx_with_snr(-2.2), &text).unwrap();
        assert!(matches!(reply, CoreReply::Delivered { receipt: 1, .. }));
    }

    #[test]
    fn emergency_rejects_other_payloads() {
        let mut svc = EmergencyService::default();
        let err = svc
            .handle(&ctx_with_snr(10.0), &sms("mum", "hi"))
            .unwrap_err();
        assert_eq!(err.to_string(), "unsupported payload");
    }
}
