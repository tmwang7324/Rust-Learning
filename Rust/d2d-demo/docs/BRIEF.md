# D2D demo: design brief (from the orchestrating session)

## Goal
A small, idiomatic Rust simulation of a direct-to-device (D2D) satellite system, for a learner
who will extend it and must be able to defend every line. Uses public information only
(no company-internal specifics). Crate: `Rust/d2d-demo` (edition 2024, deps: anyhow, thiserror).

## The user's mental model (corrected in chat)
- Phone ↔ satellite (service link) ↔ ground gateway (feeder link) ↔ mobile carrier core network.
- Only the satellite (and the gateway dish) beamform. The phone is an ordinary phone, omni antenna.
- Messaging, emergency, authentication come from the carrier's core network (SIM auth), not the satellite.
- Ground (network ops center) predicts orbits and uploads a beam plan AHEAD of time; the satellite
  steers its array onboard using its own position estimate. No per-beam real-time ground control.
- Phone pre-compensates timing advance (delay) and Doppler from broadcast ephemeris (3GPP Rel-17
  NTN style, SIB19). Real alternative: satellite compensates for beam center (unmodified LTE phones).

## Research found (no full-chain codebase exists)
- OpenAirInterface: 5G NTN, nrUE derives TA from SIB19 + own position, pre-compensates UL frequency.
  https://www.eurecom.fr/publication/7315/download/comsys-publi-7315.pdf , ESA 5G-LEO project.
- srsRAN (now under OCUDU): Rel-17 NTN mostly GEO. https://arxiv.org/pdf/2611.25206
- Rust `sgp4` crate (pure Rust, no_std) for real orbit propagation: https://docs.rs/crate/sgp4/latest
- The user's vault note: Projects/Amazon Prep/Ideas/Direct To Device D2D.md (delay, Doppler,
  weak signals, beam plan ahead of time, ~1.8 ms one-way at 550 km).

## Proposed architecture (starting point; the grill may change it)
Library crate + binary. Library errors with `thiserror`; binary uses `anyhow` (`context`, `{:#}`,
`chain()` + `downcast_ref`). Core-network services are trait objects returning
`Box<dyn Error + Send + Sync>` (the "boxing" the user asked for).

Modules:
- `ids`: SatId (Display "LEO-n"), Imsi (Display 15 digits), CellId.
- `geo`: Vec3 (+ ops), GeoPoint (lat/lon, Display), spherical Earth ECEF, elevation, angle_between.
  Constants EARTH_RADIUS_M, MU_EARTH, SPEED_OF_LIGHT. Simplification: ignore Earth rotation (ECI==ECEF).
- `orbit`: CircularOrbit {radius, inclination, raan, arg_lat_epoch, mean_motion}; state_at(t) -> StateVector;
  `passing_over(alt, incl, GeoPoint, t_overhead) -> Result<_, ConfigError>` (ascending pass:
  sin u = sin φ / sin i, Δλ = atan2(cos i sin u, cos u), Ω = λ − Δλ, u0 = u − n t);
  `with_along_track_error(m)`. Ephemeris {sat, orbit} = the PREDICTED orbit.
  Truth orbit = predicted + ~150 m along-track error; satellite onboard estimate = truth + ~30 m.
- `radio`: constants (carrier 1.9 GHz, UL bw 1.08 MHz, sat noise temp 500 K, misc loss 2 dB,
  min elevation 25°, feeder min elevation 10°, CP 4.69 µs, max freq error 1.5 kHz, min SNR text −6 dB
  (repetition), min SNR voice 3 dB); geometry(ground, sat_state) -> {slant_range, elevation, range_rate};
  doppler_hz = −range_rate/c·f; FSPL; noise = −228.6 + 10log T + 10log B; RadioPath {phone_position,
  obstruction_db}; LinkReport (sat, beam, cell, elevation, slant km, snr, uncompensated doppler,
  doppler residual, timing residual, service & feeder delay).
- `satellite`: PhasedArray {peak 36 dBi, 3° beamwidth, max scan 60°}, gain = peak − 12(θ/θ3dB)² +
  13·log10(cos scan); in-beam if off-axis ≤ θ3dB/2. Satellite {id, truth, onboard_estimate, array, plan};
  upload_plan; active_beams(t) (boresight from ONBOARD estimate to cell center); relay_uplink(t, path,
  burst) -> Result<RelayedFrame, LinkError>: checks beam coverage, SNR, timing residual, Doppler residual.
- `ground`: Cell, PlanEntry {start,end,beam_id,cell,target}, NetworkOpsCenter::build_beam_plans(horizon)
  (per 30 s slot, each cell → highest-elevation predicted sat ≥ min elevation, max beams per sat),
  Gateway::receive (feeder elevation check, adds feeder delay).
- `phone`: Phone {name, imsi, sim_key (private), location, obstruction_db, eirp −7 dBW}; builder
  `under_trees(db)`; select_satellite (highest predicted elevation ≥ min); prepare_burst (TA = 2·d_pred/c,
  freq precomp = −predicted doppler); answer_challenge.
- `messages`: Payload {AttachRequest, AuthResponse{res}, Sms{to,body}, EmergencyCall{location},
  EmergencyText{location,body}}, CoreReply {Challenge{rand}, Registered, Delivered{receipt, path_switched_from}},
  UplinkBurst, RelayedFrame.
- `core`: CoreNetwork {subscribers (imsi→key), pending challenges, contexts (serving sat), services:
  HashMap<ServiceKind, Box<dyn Service>>, xorshift rng}; toy challenge–response with std DefaultHasher
  (clearly labelled NOT real 5G-AKA); emergency allowed without registration (limited service);
  path switch between satellites without re-auth.
- `services`: SmsService (SmsError: TooLong, NoRecipient), EmergencyService (EmergencyError::
  VoiceNotSupported when link SNR < voice threshold → binary falls back to emergency text via
  `err.chain().find_map(|e| e.downcast_ref::<EmergencyError>())`).
- `error`: ConfigError, LinkError, CoreError (Service variant with #[source] Box<dyn Error>), NetworkError
  (#[from] Link, Core; UnknownSatellite; UnexpectedReply).
- `network`: Network {satellites, gateway, core, ephemerides}; uplink(t, phone, payload) and attach().
- `main`: scenario over ~600 s. Two satellites (LEO-1 overhead Kansas cell at t=60, LEO-2 passing
  offset at t=360), gateway in Colorado, cells Kansas-West + Nebraska. Phones: farm (clear sky),
  cabin (16 dB trees: text OK, voice fails → emergency-text fallback), stranger (unknown SIM; attach
  fails, emergency call still works), hiker (never attached → NotRegistered), Lisbon (no satellite in
  view). Events: attach, SMS, too-long SMS, emergency call, SMS in coverage gap, SMS via LEO-2 (path switch).
  Each event's error printed with `{:#}`; the network keeps serving others.
- Unit tests per module (overhead elevation = 90°, passing_over correctness, FSPL@550 km ≈ 152.8 dB,
  Doppler sign, auth failure, emergency w/o registration, SMS downcast).
- README: architecture diagram, real-world mapping, simplifications, sources, "extend it" exercises.

Expected link numbers (sanity): zenith SNR ≈ 15 dB; slant ~1000 km + scan loss ≈ 7–8 dB;
trees 16 dB at zenith ≈ −0.5 dB.
