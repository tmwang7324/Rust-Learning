# D2D demo: specification

Final design after the grill (`docs/GRILL.md`). The builder implements exactly this. Where this file and
`BRIEF.md` disagree, this file wins.

## 1. Purpose

A small, deterministic Rust simulation of a direct-to-device (D2D) satellite system that a learner can
read (a few sittings: ≈ 2 000 code lines + ≈ 1 600 test lines, see §10), extend, and defend line by line. It shows:

- the chain phone → satellite (service link) → gateway (feeder link) → carrier core network;
- why LEO needs timing advance and Doppler pre-compensation, computed from broadcast ephemeris;
- a phased-array beam plan built on the ground ahead of time and steered onboard;
- a link budget that decides "text works, voice does not" under trees;
- idiomatic error layering: `thiserror` enums in the library, `Box<dyn Error + Send + Sync>` from
  pluggable services, `anyhow` with context and downcasting in the binary.

Public information only. All modelling choices are labelled; nothing here describes a real operator's system.

## 2. Non-goals

- Real orbit propagation (SGP4), Earth rotation, J2, attitude dynamics.
- Real 5G-AKA, real protocol stacks (RRC, NAS), HARQ, scheduling, interference, downlink.
- Beam-centre (network-side) Doppler compensation for unmodified phones (exercise).
- Max beams per satellite, handover signalling, ephemeris validity timers (exercises).
- Performance, concurrency, async, config files, CLI flags.
- Dependencies beyond `anyhow` and `thiserror`.

## 3. Simplifications (must appear in README)

1. Spherical, non-rotating Earth: ECI == ECEF; ground points are fixed in the inertial frame.
2. Circular orbits, two-body only.
3. Satellite decodes the uplink ("regenerative-style", as in public direct-to-cell). In Rel-17 terms:
   transparent payload with the reference point at the satellite and common TA = 0; the gateway absorbs
   the feeder delay.
4. Only one-way service-link Doppler; no oscillator error; phone position is exact (perfect GNSS).
5. Thresholds marked "illustrative" in §7 are chosen for the story, not taken from a standard.
6. Authentication is a toy hash, clearly labelled NOT 5G-AKA.

## 4. Architecture

```
                      (ahead of time)
   ┌──────────────────────────┐  build_beam_plans(cells, ephemerides)   ┌─────────────────────┐
   │ ground::build_beam_plans │ ───────────── upload_plan ─────────────▶│ satellite::Satellite│
   │ (NOC, uses PREDICTED     │                                         │ truth orbit         │
   │  orbits = Ephemeris)     │                                         │ onboard estimate    │
   └──────────────────────────┘                                         │ PhasedArray + plan  │
                                                                        └─────────┬───────────┘
   broadcast ephemerides (SIB19-like)                                             │ active_beams(t)
   ┌───────────────┐   UplinkBurst (TA, freq pre-comp)   service link             │
   │ phone::Phone  │ ───────────────────────────────────────────────▶ relay_uplink(t, path, burst)
   │ omni, -7 dBW  │   RadioPath (true position, obstruction)                     │ RelayedFrame
   └───────────────┘                                                              ▼
                                                                   ┌──────────────────────────┐
                                                     feeder link   │ ground::Gateway::receive │
                                                                   │ (elevation ≥ 10°, delay) │
                                                                   └────────────┬─────────────┘
                                                                                ▼
                                          ┌──────────────────────────────────────────────────┐
                                          │ core_network::CoreNetwork                        │
                                          │  subscribers, toy auth, UE contexts (serving sat)│
                                          │  services: HashMap<ServiceKind, Box<dyn Service>>│
                                          │   ├─ SmsService       -> Err(SmsError) boxed     │
                                          │   └─ EmergencyService -> Err(EmergencyError) box │
                                          └──────────────────────────────────────────────────┘

network::Network owns satellites, gateway, core, ephemerides and wires the chain in `uplink`.
scenario builds the world + event list; main.rs runs it and prints the timeline (anyhow).
```

Dependency direction (no cycles in intent, Rust allows them anyway):
`ids, geo` ← `orbit` ← `radio` ← `messages` ← `ground, satellite, phone` ← `services` ← `core_network` ← `network` ← `scenario` ← `main`. `error` is used by all.

File layout:

```
src/lib.rs  src/main.rs  src/ids.rs  src/geo.rs  src/orbit.rs  src/radio.rs  src/messages.rs
src/satellite.rs  src/ground.rs  src/phone.rs  src/services.rs  src/core_network.rs
src/error.rs  src/network.rs  src/scenario.rs  tests/scenario.rs  README.md
```

## 5. Conventions

- Units in names: `_m`, `_s`, `_m_s`, `_hz`, `_db`, `_dbw`, `_dbi`, `_deg`, `_rad`, `_k`. Plain `f64`.
- Degrees at public API boundaries and in constants; radians only inside functions.
- Time `t_s` is seconds since scenario epoch (`f64`).
- Every public item has a one-line `///` doc. Each simplification gets a `// SIMPLIFICATION:` comment where it is applied.
- No `unwrap`/`expect` in library code except on values proven valid by construction (comment why). Tests may unwrap.
- Collections that are iterated: `BTreeMap`/`Vec`. `HashMap` only for the lookup-only service registry.
- Max 6 parameters per fn (clippy `too_many_arguments`).

## 6. Module APIs (signatures only)

### 6.1 `lib.rs`

```rust
pub mod core_network; pub mod error; pub mod geo; pub mod ground; pub mod ids; pub mod messages;
pub mod network; pub mod orbit; pub mod phone; pub mod radio; pub mod satellite; pub mod scenario;
pub mod services;
```

### 6.2 `ids.rs`

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SatId(pub u8);                 // Display: "LEO-1"

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Imsi(u64);                     // Display: 15 digits, zero-padded ("{:015}")
impl Imsi {
    pub const MAX: u64 = 999_999_999_999_999;
    pub fn new(digits: u64) -> Result<Self, ConfigError>;   // > MAX => ConfigError::InvalidImsi
    pub fn value(self) -> u64;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CellId(pub u16);               // Display: "cell-1"
```

### 6.3 `geo.rs`

```rust
pub const EARTH_RADIUS_M: f64 = 6_371_000.0;
pub const MU_EARTH_M3_S2: f64 = 3.986_004_418e14;
pub const SPEED_OF_LIGHT_M_S: f64 = 299_792_458.0;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vec3 { pub x: f64, pub y: f64, pub z: f64 }
impl Vec3 {
    pub const fn new(x: f64, y: f64, z: f64) -> Self;
    pub fn dot(self, other: Vec3) -> f64;
    pub fn norm(self) -> f64;
    pub fn unit(self) -> Vec3;                         // caller guarantees non-zero (doc it)
    pub fn angle_between_deg(self, other: Vec3) -> f64; // clamp cos to [-1, 1] before acos
}
impl std::ops::Add for Vec3 { type Output = Vec3; /* … */ }
impl std::ops::Sub for Vec3 { type Output = Vec3; /* … */ }
impl std::ops::Mul<f64> for Vec3 { type Output = Vec3; /* … */ }
impl std::ops::Neg for Vec3 { type Output = Vec3; /* … */ }

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GeoPoint { pub lat_deg: f64, pub lon_deg: f64 }
impl GeoPoint {
    pub const fn new(lat_deg: f64, lon_deg: f64) -> Self;
    pub fn to_ecef(self) -> Vec3;                       // on the sphere, altitude 0
}
impl std::fmt::Display for GeoPoint { /* "38.90°N 100.50°W" */ }

/// Elevation of `target` above the local horizon at `ground` (spherical Earth), degrees.
pub fn elevation_deg(ground: Vec3, target: Vec3) -> f64;   // 90 - angle(ground, target - ground)
```

### 6.4 `orbit.rs`

Formulas (u = argument of latitude, P/Q = in-plane unit vectors):

```
n  = sqrt(MU / r^3)
u(t) = u0 + n t
P = (cos Ω, sin Ω, 0)
Q = (-sin Ω cos i, cos Ω cos i, sin i)
r(t) = r (cos u P + sin u Q)
v(t) = r n (-sin u P + cos u Q)
passing_over (ascending pass, non-rotating Earth):
  sin u = sin φ / sin i          (|φ| > i  => ConfigError::LatitudeNotReachable)
  Δλ = atan2(cos i sin u, cos u)
  Ω  = λ - Δλ
  u0 = u - n t_overhead
along-track error e_m: u0 += e_m / r
```

```rust
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StateVector { pub position: Vec3, pub velocity: Vec3 }

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CircularOrbit { radius_m: f64, inclination_rad: f64, raan_rad: f64,
                           arg_lat_epoch_rad: f64, mean_motion_rad_s: f64 }
impl CircularOrbit {
    pub fn new(altitude_m: f64, inclination_deg: f64, raan_deg: f64, arg_lat_epoch_deg: f64)
        -> Result<Self, ConfigError>;                    // altitude_m <= 0 => InvalidAltitude
    pub fn passing_over(altitude_m: f64, inclination_deg: f64, target: GeoPoint, t_overhead_s: f64)
        -> Result<Self, ConfigError>;
    pub fn with_along_track_error(self, error_m: f64) -> Self;   // by value: Copy type, returns new
    pub fn state_at(&self, t_s: f64) -> StateVector;
    pub fn altitude_m(&self) -> f64;
    pub fn period_s(&self) -> f64;
}

/// Broadcast prediction of a satellite's orbit (the SIB19-like data phones and the NOC use).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ephemeris { pub sat: SatId, pub orbit: CircularOrbit }
```

### 6.5 `radio.rs`

```rust
pub const CARRIER_HZ: f64 = 1.9e9;
pub const UL_BANDWIDTH_HZ: f64 = 1.08e6;
pub const BOLTZMANN_DBW_PER_K_HZ: f64 = -228.6;
pub const SAT_NOISE_TEMP_K: f64 = 500.0;
pub const MISC_LOSS_DB: f64 = 2.0;
pub const PHONE_EIRP_DBW: f64 = -7.0;
pub const MIN_ELEVATION_DEG: f64 = 25.0;
pub const FEEDER_MIN_ELEVATION_DEG: f64 = 10.0;
pub const CYCLIC_PREFIX_S: f64 = 4.69e-6;
pub const MAX_FREQ_ERROR_HZ: f64 = 1_500.0;
pub const MIN_SNR_TEXT_DB: f64 = -6.0;
pub const MIN_SNR_VOICE_DB: f64 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Geometry { pub slant_range_m: f64, pub elevation_deg: f64, pub range_rate_m_s: f64 }

/// range_rate = (sat.pos - ground) · sat.vel / |sat.pos - ground|   (ground is static)
pub fn geometry(ground: Vec3, sat: &StateVector) -> Geometry;
pub fn doppler_hz(range_rate_m_s: f64) -> f64;           // -range_rate / c * CARRIER_HZ
pub fn fspl_db(distance_m: f64) -> f64;                   // 20 log10(4 π d f / c)
pub fn noise_dbw(temp_k: f64, bandwidth_hz: f64) -> f64;  // -228.6 + 10log T + 10log B
pub fn one_way_delay_s(distance_m: f64) -> f64;           // d / c
/// SNR = eirp - fspl + rx_gain - losses - noise(SAT_NOISE_TEMP_K, UL_BANDWIDTH_HZ)
pub fn uplink_snr_db(eirp_dbw: f64, distance_m: f64, rx_gain_dbi: f64, losses_db: f64) -> f64;

/// Physical truth about where the phone is. The network never reads this except through physics.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RadioPath { pub phone_position: Vec3, pub obstruction_db: f64 }

#[derive(Debug, Clone, PartialEq)]
pub struct LinkReport {
    pub sat: SatId, pub beam_id: u8, pub cell: CellId,
    pub elevation_deg: f64, pub slant_range_m: f64, pub snr_db: f64,
    pub doppler_hz: f64,            // uncompensated
    pub doppler_residual_hz: f64,   // after phone pre-compensation
    pub timing_residual_s: f64,     // 2 d_true / c - TA
    pub service_delay_s: f64,       // one way
    pub feeder_delay_s: f64,        // one way, filled by Gateway
}
impl std::fmt::Display for LinkReport {
    // "LEO-1 beam 0 cell-1 | el 81.4° 556 km | SNR 14.6 dB | Doppler +6.63 kHz (resid 11.7 Hz) | TA err 0.14 µs | delay 1.85+2.02 ms"
}
```

### 6.6 `messages.rs`

```rust
#[derive(Debug, Clone, PartialEq)]
pub enum Payload {
    AttachRequest,
    AuthResponse { res: u64 },
    Sms { to: String, body: String },
    EmergencyCall { location: GeoPoint },
    EmergencyText { location: GeoPoint, body: String },
}
impl Payload {
    pub fn service_kind(&self) -> Option<ServiceKind>;   // None for Attach/Auth
    pub fn is_emergency(&self) -> bool;
    pub fn label(&self) -> &'static str;                  // "attach", "SMS", "emergency call", ...
}

#[derive(Debug, Clone, PartialEq)]
pub enum CoreReply {
    Challenge { rand: u64 },
    Registered,
    Delivered { receipt: u32, path_switched_from: Option<SatId> },
    EmergencyConnected { psap: &'static str },
}
impl std::fmt::Display for CoreReply { /* "delivered, receipt #1 (path switched from LEO-1)" */ }

#[derive(Debug, Clone, PartialEq)]
pub struct UplinkBurst {
    pub imsi: Imsi, pub payload: Payload,
    pub timing_advance_s: f64, pub freq_offset_hz: f64, pub eirp_dbw: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RelayedFrame { pub imsi: Imsi, pub payload: Payload, pub link: LinkReport }
```

### 6.7 `satellite.rs`

```rust
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhasedArray { pub peak_gain_dbi: f64, pub beamwidth_deg: f64, pub max_scan_deg: f64,
                         pub scan_loss_exponent: f64 }
impl Default for PhasedArray { /* 36 dBi, 3°, 60°, 1.3 */ }
impl PhasedArray {
    /// peak - 12 (off/θ3dB)^2 + 10·n·log10(cos scan). Valid inside the main lobe only.
    pub fn gain_dbi(&self, off_axis_deg: f64, scan_deg: f64) -> f64;
    pub fn in_beam(&self, off_axis_deg: f64) -> bool;    // off_axis <= beamwidth / 2
    pub fn can_scan(&self, scan_deg: f64) -> bool;       // scan <= max_scan
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActiveBeam { pub beam_id: u8, pub cell: CellId, pub boresight: Vec3, pub scan_deg: f64 }

#[derive(Debug, Clone)]
pub struct Satellite { id: SatId, truth: CircularOrbit, onboard_estimate: CircularOrbit,
                       array: PhasedArray, plan: Vec<PlanEntry> }
impl Satellite {
    pub fn new(id: SatId, truth: CircularOrbit, onboard_error_m: f64, array: PhasedArray) -> Self;
    pub fn id(&self) -> SatId;
    pub fn truth_state(&self, t_s: f64) -> StateVector;
    pub fn upload_plan(&mut self, plan: Vec<PlanEntry>);   // takes ownership, replaces old plan
    /// Boresight = unit(target - ONBOARD estimate position); scan = angle(boresight, -truth position).
    /// Edition 2024: the returned iterator captures `&self` without `+ '_`.
    pub fn active_beams(&self, t_s: f64) -> impl Iterator<Item = ActiveBeam>;
    /// Checks, in order: in a beam (and scannable) → SNR ≥ MIN_SNR_TEXT_DB → |timing residual| ≤ CP
    /// → |Doppler residual| ≤ MAX_FREQ_ERROR_HZ. Uses TRUTH position for physics.
    pub fn relay_uplink(&self, t_s: f64, path: &RadioPath, burst: UplinkBurst)
        -> Result<RelayedFrame, LinkError>;
}
```

`relay_uplink` details: off-axis = angle(boresight, phone − truth position); pick the in-beam active beam
with the smallest off-axis; `losses = MISC_LOSS_DB + path.obstruction_db`; `feeder_delay_s = 0.0` here.

### 6.8 `ground.rs`

```rust
pub const SLOT_S: f64 = 30.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cell { pub id: CellId, pub name: &'static str, pub center: GeoPoint }

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlanEntry { pub start_s: f64, pub end_s: f64, pub beam_id: u8, pub cell: CellId,
                       pub target: GeoPoint }
impl PlanEntry { pub fn is_active(&self, t_s: f64) -> bool; }   // start <= t < end

/// NOC: for each slot [k·SLOT_S, (k+1)·SLOT_S) up to horizon, assign each cell to the satellite with
/// the highest PREDICTED elevation at slot start, provided elevation ≥ MIN_ELEVATION_DEG at BOTH
/// slot start and slot end. beam_id = index of the cell within that satellite's slot (0, 1, ...).
pub fn build_beam_plans(cells: &[Cell], ephemerides: &[Ephemeris], horizon_s: f64)
    -> BTreeMap<SatId, Vec<PlanEntry>>;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gateway { pub name: &'static str, pub location: GeoPoint }
impl Gateway {
    /// elevation < FEEDER_MIN_ELEVATION_DEG => LinkError::FeederLinkDown; else fills feeder_delay_s.
    pub fn receive(&self, sat: SatId, sat_state: &StateVector, frame: RelayedFrame)
        -> Result<RelayedFrame, LinkError>;
}
```

### 6.9 `phone.rs`

```rust
#[derive(Debug, Clone)]
pub struct Phone { pub name: &'static str, imsi: Imsi, sim_key: u64, location: GeoPoint,
                   obstruction_db: f64, eirp_dbw: f64 }
impl Phone {
    pub fn new(name: &'static str, imsi: Imsi, sim_key: u64, location: GeoPoint) -> Self; // eirp = PHONE_EIRP_DBW
    pub fn under_trees(self, obstruction_db: f64) -> Self;      // consuming builder
    pub fn imsi(&self) -> Imsi;
    pub fn location(&self) -> GeoPoint;
    pub fn radio_path(&self) -> RadioPath;
    /// Highest PREDICTED elevation ≥ MIN_ELEVATION_DEG, else LinkError::NoSatelliteInView.
    pub fn select_satellite<'a>(&self, t_s: f64, ephemerides: &'a [Ephemeris])
        -> Result<&'a Ephemeris, LinkError>;
    /// TA = 2 d_pred / c ; freq_offset = -doppler_pred. Uses only the ephemeris + own position.
    pub fn prepare_burst(&self, t_s: f64, eph: &Ephemeris, payload: Payload) -> UplinkBurst;
    pub fn answer_challenge(&self, rand: u64) -> u64;         // core_network::toy_auth(sim_key, rand)
}
```

### 6.10 `services.rs`

```rust
pub type ServiceError = Box<dyn std::error::Error + Send + Sync>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ServiceKind { Sms, Emergency }
impl fmt::Display for ServiceKind { /* "SMS", "emergency" (review S5: Display, not Debug, in error text) */ }

#[derive(Debug, Clone, PartialEq)]
pub struct ServiceContext { pub imsi: Imsi, pub registered: bool, pub link: LinkReport,
                            pub path_switched_from: Option<SatId> }

pub trait Service {
    fn handle(&mut self, ctx: &ServiceContext, payload: &Payload) -> Result<CoreReply, ServiceError>;
}

pub const SMS_MAX_CHARS: usize = 160;

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum SmsError {
    #[error("message is {len} characters, limit is {max}")] TooLong { len: usize, max: usize },
    #[error("no recipient")] NoRecipient,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum EmergencyError {
    #[error("voice needs {required_db:.1} dB SNR, link has {snr_db:.1} dB")]
    VoiceNotSupported { snr_db: f64, required_db: f64 },
}

#[derive(Debug, Default)] pub struct SmsService { next_receipt: u32 }
#[derive(Debug, Default)] pub struct EmergencyService { next_receipt: u32 }
impl Service for SmsService { /* Sms only; len = body.chars().count(); other payload => Err("unsupported payload".into()) */ }
impl Service for EmergencyService { /* Call: snr ≥ MIN_SNR_VOICE_DB => EmergencyConnected{psap:"PSAP (toy)"}; Text => Delivered */ }
```

Receipts start at 1, are per service, and are only consumed on success (a TooLong SMS does not use one).

### 6.11 `core_network.rs`

```rust
/// TOY challenge-response. NOT 5G-AKA. Same function on the "SIM" and in the "HSS".
pub fn toy_auth(key: u64, rand: u64) -> u64;   // std DefaultHasher over (key, rand)

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UeContext { pub serving_sat: SatId }

pub struct CoreNetwork {
    subscribers: BTreeMap<Imsi, u64>,
    pending: BTreeMap<Imsi, u64>,                       // imsi -> rand
    contexts: BTreeMap<Imsi, UeContext>,
    services: HashMap<ServiceKind, Box<dyn Service>>,   // lookup only
    rng: XorShift64,                                    // private struct, method next_u64 (not `gen`)
}
impl CoreNetwork {
    pub fn new(seed: u64) -> Self;   // registers SmsService and EmergencyService
    pub fn provision(&mut self, imsi: Imsi, key: u64);
    pub fn register_service(&mut self, kind: ServiceKind, service: Box<dyn Service>);
    pub fn is_registered(&self, imsi: Imsi) -> bool;
    pub fn handle(&mut self, frame: RelayedFrame) -> Result<CoreReply, CoreError>;
}
```

`handle` rules:

| Payload | Rule |
|---|---|
| `AttachRequest` | unknown IMSI ⇒ `UnknownSubscriber`; else store rand in `pending`, reply `Challenge{rand}` |
| `AuthResponse{res}` | no pending ⇒ `NoPendingChallenge`; mismatch ⇒ `AuthFailed`; else context `serving_sat = frame.link.sat`, reply `Registered` |
| `Sms` | not registered ⇒ `NotRegistered` |
| `EmergencyCall`, `EmergencyText` | allowed without registration ("limited service") |
| any service payload | if registered and `serving_sat != frame.link.sat` ⇒ `path_switched_from = Some(old)` and update context (no re-auth); missing service ⇒ `NoService`; service error ⇒ `CoreError::Service { kind, source }` |

### 6.12 `error.rs`

```rust
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ConfigError {
    #[error("altitude must be positive, got {altitude_m} m")] InvalidAltitude { altitude_m: f64 },
    #[error("latitude {lat_deg}° is not reachable with inclination {inclination_deg}°")]
    LatitudeNotReachable { lat_deg: f64, inclination_deg: f64 },
    #[error("IMSI {0} has more than 15 digits")] InvalidImsi(u64),
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum LinkError {
    #[error("no satellite above {min_elevation_deg}° in view")] NoSatelliteInView { min_elevation_deg: f64 },
    #[error("{sat}: phone is not inside any active beam")] NotInBeam { sat: SatId },
    #[error("SNR {snr_db:.1} dB below {required_db:.1} dB")] SnrTooLow { snr_db: f64, required_db: f64 },
    #[error("timing error {residual_us:.2} µs exceeds cyclic prefix {limit_us:.2} µs")]
    TimingOutsideCp { residual_us: f64, limit_us: f64 },
    #[error("frequency error {residual_hz:.0} Hz exceeds {limit_hz:.0} Hz")]
    DopplerResidual { residual_hz: f64, limit_hz: f64 },
    #[error("feeder link to {sat} down (elevation {elevation_deg:.1}°)")]
    FeederLinkDown { sat: SatId, elevation_deg: f64 },
}

#[derive(Debug, thiserror::Error)]   // no Clone/PartialEq: holds a Box<dyn Error>
pub enum CoreError {
    #[error("unknown subscriber {0}")] UnknownSubscriber(Imsi),
    #[error("subscriber {0} is not registered")] NotRegistered(Imsi),
    #[error("no pending challenge for {0}")] NoPendingChallenge(Imsi),
    #[error("authentication failed for {0}")] AuthFailed(Imsi),
    #[error("no {0} service")] NoService(ServiceKind),
    #[error("{kind} service refused the request")]
    Service { kind: ServiceKind, #[source] source: ServiceError },
}

#[derive(Debug, thiserror::Error)]
pub enum NetworkError {
    #[error("radio link failed")] Link(#[from] LinkError),
    #[error("core network rejected the request")] Core(#[from] CoreError),
    #[error("ephemeris names unknown satellite {0}")] UnknownSatellite(SatId),
    #[error("expected {expected}, got {got:?}")] UnexpectedReply { expected: &'static str, got: CoreReply },
}
```

Rule (GRILL Q17): a variant that has a source never repeats the source text in its own message.

Propagation:

```
SmsError / EmergencyError --Box (ServiceError)--> CoreError::Service{#[source]}
LinkError  --#[from]--> NetworkError::Link
CoreError  --#[from]--> NetworkError::Core
NetworkError --anyhow::Error::from--> main   (no per-event .context: the printed `t=<t>s <phone> <action>` prefix already says what was attempted; .context is shown on `scenario::build()`, layer 3 review S1/P3)
main: println!("t=70s cabin emergency call -> ERR {err:#}")  =>  "... -> ERR core network rejected the request:
                                emergency service refused the request: voice needs 3.0 dB SNR, link has -2.2 dB"
main: err.chain().find_map(|e| e.downcast_ref::<EmergencyError>()) => fallback to EmergencyText
```

### 6.13 `network.rs`

```rust
#[derive(Debug, Clone, PartialEq)]
pub struct Delivery { pub reply: CoreReply, pub link: LinkReport }

pub struct Network { satellites: Vec<Satellite>, gateway: Gateway, core: CoreNetwork,
                     ephemerides: Vec<Ephemeris> }
impl Network {
    /// Builds beam plans from `ephemerides` and uploads them (moves each Vec<PlanEntry> into its satellite).
    pub fn new(satellites: Vec<Satellite>, ephemerides: Vec<Ephemeris>, gateway: Gateway,
               core: CoreNetwork, cells: &[Cell], horizon_s: f64) -> Self;
    pub fn ephemerides(&self) -> &[Ephemeris];
    /// phone.select_satellite → prepare_burst → satellite.relay_uplink → gateway.receive → core.handle.
    /// The satellite borrow ends at the owned RelayedFrame before `self.core` is borrowed mutably.
    pub fn uplink(&mut self, t_s: f64, phone: &Phone, payload: Payload) -> Result<Delivery, NetworkError>;
    /// AttachRequest, expect Challenge, AuthResponse, expect Registered (both at t_s).
    pub fn attach(&mut self, t_s: f64, phone: &Phone) -> Result<Delivery, NetworkError>;
}
```

### 6.14 `scenario.rs`

```rust
#[derive(Debug, Clone, PartialEq)]
pub enum Action { Attach, Sms { to: &'static str, body: String }, EmergencyCall, EmergencyText { body: &'static str } }

#[derive(Debug, Clone, PartialEq)]
pub struct Event { pub t_s: f64, pub phone: &'static str, pub action: Action }

pub struct World { pub network: Network, pub phones: Vec<Phone> }
impl World {
    /// Looks the phone up in `self.phones` directly (not via a `&self` helper) so `self.network`
    /// can be borrowed mutably at the same time (disjoint field borrows).
    pub fn run_event(&mut self, event: &Event) -> Result<Delivery, NetworkError>;
}
pub fn build() -> Result<World, ConfigError>;
pub fn events() -> Vec<Event>;     // separate from World on purpose (GRILL Q19b)

// Added in T8 (layer 3 review P4): single source of the scenario constants for build() and main's header.
pub const HORIZON_S: f64;
pub fn cells() -> [Cell; 2];
pub fn gateway() -> Gateway;
pub const EMERGENCY_FALLBACK_TEXT: &str;
```

Unknown phone name in an event is a programming error: `run_event` may `panic!` with a clear message (documented); the scenario is static.

### 6.15 `main.rs`

```rust
fn main() -> anyhow::Result<()>;
```

- `let mut world = scenario::build().context("building the demo world")?;`
- Print header (satellites, cells, gateway, plan summary: one line per plan entry run, e.g. `LEO-1 cell-1 0–180 s (beam 0)`). Runs are read from the plans uploaded to the satellites (`Satellite::plan`) and merged with `ground::merge_runs`, so the header cannot drift from what was uploaded (layer 3 review S3).
- For each event, print one line `t=<t>s <phone> <action> -> OK <reply> | <LinkReport>` or
  `t=<t>s <phone> <action> -> ERR <err:#>`.
- For an `EmergencyCall` error whose chain contains `EmergencyError::VoiceNotSupported`, print the ERR line,
  then run `EmergencyText` at the same time and print `   -> FALLBACK emergency text: OK <reply> | <link>`.
- Errors never abort the run. `main` returns `Err` only if `build()` fails.

## 7. Constants

| Name | Value | Source / status |
|---|---|---|
| EARTH_RADIUS_M | 6 371 000 m | mean Earth radius |
| MU_EARTH_M3_S2 | 3.986004418e14 | WGS-84 |
| SPEED_OF_LIGHT_M_S | 299 792 458 | SI definition |
| BOLTZMANN_DBW_PER_K_HZ | −228.6 | 10·log10(1.380649e-23) |
| altitude / inclination | 550 km / 53° | common public LEO shell; illustrative |
| CARRIER_HZ | 1.9 GHz | PCS uplink band (LTE band 25: 1850–1915 MHz) |
| UL_BANDWIDTH_HZ | 1.08 MHz | 6 PRB × 180 kHz, LTE 1.4 MHz channel |
| PHONE_EIRP_DBW | −7 dBW | 23 dBm power class 3, 0 dBi; 3GPP NTN budgets use 20 dBm [GRILL S3] |
| SAT_NOISE_TEMP_K | 500 K | illustrative |
| MISC_LOSS_DB | 2 dB | illustrative (polarization, atmosphere) |
| PhasedArray | 36 dBi, 3°, 60°, n = 1.3 | 36 ≈ 32400/3² ; n = 1.3 ⇒ 3.9 dB at 60° [GRILL S7] |
| MIN_ELEVATION_DEG | 25° | illustrative; ⇒ nadir angle 56.5° < 60° scan |
| FEEDER_MIN_ELEVATION_DEG | 10° | illustrative |
| CYCLIC_PREFIX_S | 4.69 µs | LTE/NR 15 kHz normal CP |
| MAX_FREQ_ERROR_HZ | 1.5 kHz | illustrative: 10 % of 15 kHz SCS |
| MIN_SNR_TEXT_DB | −6 dB | illustrative (text with repetition) |
| MIN_SNR_VOICE_DB | 3 dB | illustrative |
| SMS_MAX_CHARS | 160 | GSM 7-bit single SMS |
| SLOT_S / horizon | 30 s / 600 s | illustrative |
| prediction error (truth vs ephemeris) | +150 m along-track | illustrative |
| onboard estimate error | +30 m along-track | illustrative |
| core RNG seed | 0x2545_F491_4F6C_DD1D | arbitrary, fixed |

Sanity values (tests use these with tolerances):

| Quantity | Value |
|---|---|
| FSPL at 550 km, 1.9 GHz | 152.83 dB |
| Noise, 500 K, 1.08 MHz | −141.28 dBW |
| SNR at zenith, beam centre, clear sky | 15.45 dB |
| SNR at 30° el (slant 993 km, scan 52.9°) | ≈ 7.5 dB |
| SNR at 25° el (slant 1124 km, scan 56.5°) | ≈ 5.9 dB |
| Orbit period at 550 km | ≈ 5 730 s |
| Orbital speed at 550 km | ≈ 7 589 m/s |
| One-way delay at zenith | 1.835 ms ; TA 3.67 ms |

## 8. Scenario

World (all positions are GeoPoint lat, lon in degrees):

| Item | Definition |
|---|---|
| cell-1 "Kansas-West" | (38.90, −100.50) |
| cell-2 "Nebraska" | (41.50, −100.00) |
| Gateway "Colorado GW" | (39.30, −103.70) |
| LEO-1 predicted | `passing_over(550 km, 53°, cell-1 centre, t = 60 s)` |
| LEO-2 predicted | `passing_over(550 km, 53°, (38.90, −102.50), t = 420 s)` |
| truth | predicted `.with_along_track_error(150.0)`; `Satellite::new(id, truth, 30.0, PhasedArray::default())` |
| farm | IMSI 310 170 000 000 001, key provisioned, (38.95, −100.45), clear |
| cabin | IMSI …002, provisioned, (38.85, −100.60), `under_trees(16.0)` |
| stranger | IMSI 999 990 000 000 777, NOT provisioned, (38.92, −100.52) |
| hiker | IMSI …004, provisioned, (41.45, −100.05), never attaches |
| lisbon | IMSI …005, provisioned, (38.72, −9.14) |

Predicted coverage (elevation ≥ 25°): cell-1 by LEO-1 ≈ t −74…194 s, by LEO-2 ≈ 306…573 s; gap ≈ 195…305 s.
Beam plan: LEO-1 serves cell-1 in slots 0–180 s, LEO-2 in slots 330–570 s; no cell-1 entry in [180, 330).
Lisbon never sees a satellite (non-rotating Earth, 600 s).

Events and expected outcomes (numbers ±0.5 dB / ±0.5 kHz; computed with the formulas above):

| # | t (s) | phone | action | expected | link (approx) |
|---|---|---|---|---|---|
| 1 | 20 | farm | Attach | OK Registered via LEO-1 | el 60°, SNR 13.3, Doppler +22.0 kHz |
| 2 | 30 | cabin | Attach | OK Registered via LEO-1 | el 68°, SNR −2.7 |
| 3 | 45 | stranger | Attach | ERR `CoreError::UnknownSubscriber` | el 78°, SNR 15.1 |
| 4 | 50 | farm | Sms "Running late, all fine" | OK Delivered receipt 1, no path switch | el 81°, SNR 14.6 |
| 5 | 70 | cabin | EmergencyCall | ERR `EmergencyError::VoiceNotSupported` (SNR −2.2 < 3) then FALLBACK EmergencyText OK Delivered receipt 1 | el 81°, SNR −2.2 |
| 6 | 100 | stranger | EmergencyCall | OK EmergencyConnected (limited service, never registered) | el 61°, SNR 13.7, Doppler −21.6 kHz |
| 7 | 110 | farm | Sms with 200-char body | ERR `SmsError::TooLong { len: 200, max: 160 }` | el 55°, SNR 12.6 |
| 8 | 130 | hiker | Sms | ERR `CoreError::NotRegistered` (radio OK via LEO-1 cell-2 beam) | el 55°, SNR 12.6 |
| 9 | 140 | lisbon | Sms | ERR `LinkError::NoSatelliteInView` | — |
| 10 | 240 | farm | Sms | ERR `LinkError::NoSatelliteInView` (gap between passes) | — |
| 11 | 420 | farm | Sms | OK Delivered receipt 2, path switched from LEO-1 (no re-auth) | LEO-2, el 71°, SNR 14.1 |
| 12 | 450 | cabin | Sms "Still OK" | OK Delivered receipt 3, path switched from LEO-1 | LEO-2, el 75°, SNR −2.4 |

Across all OK events: |timing residual| ≤ 0.6 µs, |Doppler residual| ≤ 15 Hz, feeder delay 1.9–3.1 ms, gateway elevation ≥ 33°.

## 9. Tests

Floating-point checks use a local `fn assert_close(a: f64, b: f64, tol: f64)` (one per test module or a
`#[cfg(test)] pub(crate) mod test_util` in `lib.rs`). Error checks use `matches!`.

Unit tests (`#[cfg(test)] mod tests` in each file):

| Module | Test |
|---|---|
| ids | `SatId(1)` displays `LEO-1`; `Imsi` displays 15 digits; `Imsi::new(10^15)` is `InvalidImsi` |
| geo | point directly above ground ⇒ elevation 90°; `angle_between_deg` of x and y = 90; GeoPoint Display |
| orbit | `|position|` = R + h for several t; `|velocity|` = sqrt(μ/r); `passing_over` ⇒ elevation 90 ± 1e-6 at t_overhead; latitude 60° with 53° inclination ⇒ `LatitudeNotReachable`; along-track error 150 m shifts position by 150 ± 1 m; period ≈ 5 730 s ± 5 |
| radio | FSPL(550 km) = 152.83 ± 0.01; noise = −141.28 ± 0.01; zenith SNR 15.45 ± 0.05; receding range rate ⇒ negative Doppler; zenith geometry range_rate ≈ 0 |
| satellite | gain(0, 0) = 36; gain(1.5, 0) = 33; gain(0, 60) = 36 − 3.91 ± 0.01; `in_beam(1.6)` false; relay happy path; empty plan ⇒ `NotInBeam`; obstruction 30 dB ⇒ `SnrTooLow`; farm at t = 110 using an ephemeris with 20 km along-track error ⇒ `TimingOutsideCp` (≈ 70 µs; do NOT use t = 60, near zenith the range error is second-order ≈ 2.4 µs); farm burst with `freq_offset_hz = 0` at t = 110 (≈ −25 kHz) ⇒ `DopplerResidual` |
| ground | plan for LEO-1/cell-1 covers [0, 180), LEO-2/cell-1 covers [330, 570), nothing for cell-1 in [180, 330); `PlanEntry::is_active` half-open; gateway rejects LEO-1 truth state at t = 400 (below 10°) with `FeederLinkDown` |
| phone | Lisbon ⇒ `NoSatelliteInView`; `prepare_burst` TA within 1 µs of 2·d_true/c; `under_trees` sets obstruction |
| services | 161 chars ⇒ `TooLong`; empty `to` ⇒ `NoRecipient`; emergency call at SNR 0 ⇒ `VoiceNotSupported`; non-SMS payload to SmsService ⇒ error whose Display is "unsupported payload" |
| core_network | attach ⇒ Challenge ⇒ Registered; wrong `res` ⇒ `AuthFailed`; unknown IMSI ⇒ `UnknownSubscriber`; SMS before attach ⇒ `NotRegistered`; emergency without registration ⇒ OK; serving sat change ⇒ `path_switched_from`; `CoreError::Service` source downcasts to `SmsError` via `std::error::Error::source` |
| error | `format!("{:#}", anyhow::Error::from(NetworkError::Core(CoreError::NotRegistered(imsi))))` contains "not registered" exactly once |
| network | end-to-end attach of farm at t = 20 ⇒ Registered; ephemeris for unknown SatId ⇒ `UnknownSatellite` |

Integration tests (`tests/scenario.rs`):

1. `scenario_outcomes_match_spec`: build the world, run all 12 events through `World::run_event`, assert each
   result against the table in §8 with `matches!` (event 5 asserts the Err and downcasts to `EmergencyError`).
2. `emergency_text_fallback_succeeds`: cabin `EmergencyText` at t = 70 ⇒ Delivered.
3. `binary_prints_timeline`: run `env!("CARGO_BIN_EXE_d2d-demo")` via `std::process::Command`; exit status 0;
   stdout has 12 lines starting with `t=`, exactly 1 line containing `FALLBACK`, 6 `-> OK`, 6 `-> ERR`
   (events 1, 2, 4, 6, 11, 12 OK; 3, 5, 7, 8, 9, 10 ERR).
4. `binary_is_deterministic`: run the binary twice, stdouts identical.

## 10. Size budget (lines incl. doc comments, excl. `tests/`)

| File | Budget |
|---|---|
| ids 45, geo 100, orbit 110, radio 120, messages 70, satellite 130, ground 110, phone 80 | 765 |
| services 90, core_network 130, error 60, network 90, scenario 110, main 70, lib 15 | 565 |
| unit tests inside files | included above, ≈ 300 of the total |
| **Total src/** | **≈ 1 200–1 350** (logic ≈ 900) |
| tests/scenario.rs | ≈ 100 |

If a file blows its budget by > 30 %, simplify before adding.

**Actual, after build and review (layer 3 review P1, orchestrator decision).** `src/` is 3 438 lines: ≈ 2 030 non-test (code + doc comments) and ≈ 1 410 in-file unit tests (98 tests); `tests/scenario.rs` 165. Per file (total / non-test): satellite 426/212, core_network 398/186, ground 319/149, services 278/154, network 267/120, scenario 262/236, radio 241/143, orbit 216/124, phone 209/122, messages 204/141, geo 189/126, error 159/135, main 112/112, ids 81/55, lib 77/17.
Decision: the overage was **accepted, not trimmed**. It comes from (1) a doc comment on every public item (§5), (2) review rounds that added tests pinning decided behaviour, and (3) shared test fixtures. The non-test code is about 2× the original logic estimate. The budget was a planning guess made before those rules were applied. Trimming would remove tests or docs a learner needs. Open for the user to overrule: candidates to simplify first are `satellite.rs` and `core_network.rs`.

## 11. Acceptance criteria

1. `cargo build` succeeds with no warnings.
2. `cargo test` passes (unit + integration).
3. `cargo clippy --all-targets -- -D warnings` is clean.
4. `cargo fmt --check` is clean.
5. `cargo run` prints the header and the 12-event timeline with the outcomes of §8, including one FALLBACK line, and exits 0.
6. No dependencies beyond `anyhow` and `thiserror`; no `unsafe`; no `unwrap()` in library non-test code without a comment proving it cannot fail.
7. README.md contains: architecture diagram, real-world mapping table (module ↔ real component), the simplifications of §3, the source list from GRILL.md, and "Extend it" exercises (Earth rotation, beam-centre Doppler compensation, max beams per satellite, SIB19 validity timer, SGP4 via the `sgp4` crate, a third satellite).
