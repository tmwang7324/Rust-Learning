# d2d-demo

A small, deterministic Rust simulation of a direct-to-device (D2D) satellite system, written to be read
and then extended. It is not tiny: about 2,030 lines of code (doc comments included) plus about 1,580
lines of tests, so plan a few sittings, starting with `scenario.rs` and `network.rs`. A phone sends a text or an emergency call up to a low-Earth-orbit
satellite (service link), the satellite relays it to a gateway (feeder link), and the gateway hands it to
a carrier core network. Along the way you meet timing advance and Doppler pre-compensation computed from
broadcast orbit predictions, a phased-array beam plan built on the ground and steered onboard, and a link
budget that decides "text works, voice does not" under trees. On the Rust side it shows error layering:
`thiserror` enums in the library, boxed errors from pluggable services, and `anyhow` with context and
downcasting in the binary. Everything uses public information only; nothing here describes a real
operator's system, and every number that is not a standard value is marked "illustrative".

```
cargo run      # prints the timeline below
cargo test     # unit tests plus tests/scenario.rs (library and binary)
```

## Architecture

```
                      (ahead of time: build_beam_plans(cells, ephemerides, horizon_s))
   +--------------------------+                                         +---------------------+
   | ground::build_beam_plans | ------------- upload_plan ------------->| satellite::Satellite|
   | (NOC, uses PREDICTED     |                                         | truth orbit         |
   |  orbits = Ephemeris)     |                                         | onboard estimate    |
   +--------------------------+                                         | PhasedArray + plan  |
                                                                        +---------+-----------+
   broadcast ephemerides (SIB19-like)                                             |
   +---------------+   UplinkBurst (TA, freq pre-comp)   service link             | active_beams(t)
   | phone::Phone  | -----------------------------------------------> relay_uplink(t, path, burst)
   | omni, -7 dBW  |   RadioPath (true position, obstruction)                     | RelayedFrame
   +---------------+                                                              v
                                                                   +--------------------------+
                                                     feeder link   | ground::Gateway::receive |
                                                                   | (elevation >= 10 deg)    |
                                                                   +------------+-------------+
                                                                                v
                                          +--------------------------------------------------+
                                          | core_network::CoreNetwork                        |
                                          |  subscribers, toy auth, UE contexts (serving sat)|
                                          |  services: HashMap<ServiceKind, Box<dyn Service>>|
                                          |   +- SmsService       -> Err(SmsError) boxed     |
                                          |   +- EmergencyService -> Err(EmergencyError) box |
                                          +--------------------------------------------------+

network::Network owns satellites, gateway, core and ephemerides and wires the chain in `uplink`.
scenario builds the world and the event list; main.rs runs it and prints the timeline (anyhow).
```

Dependency direction, roughly bottom to top: `ids, geo` <- `orbit` <- `radio` <- `messages` <-
`ground, satellite, phone` <- `services` <- `core_network` <- `network` <- `scenario` <- `main`. The exceptions
(Rust allows cycles between modules of one crate): `messages` and `services` use each other (`Payload` names
`ServiceKind`; services take and return `Payload` and `CoreReply`), `satellite` uses `ground` (`PlanEntry`),
`phone` uses `core_network` (`toy_auth`), and `error` depends on `messages` and `services` (its variants
hold a `CoreReply` and a `ServiceKind`) while nearly everything uses `error`.

## Modules and their real-world counterparts

| Module | What it models | Real-world counterpart |
|---|---|---|
| `ids`, `geo` | identifiers, vectors, ground points | (plain maths; `Imsi` is the SIM's subscriber identity) |
| `orbit` | circular two-body orbit, `Ephemeris` | satellite ephemeris broadcast to phones (SIB19 in 3GPP NTN) |
| `radio` | slant range, Doppler, free-space loss, SNR, `LinkReport` | link-budget calculation |
| `messages` | `Payload`, `UplinkBurst`, `RelayedFrame`, `CoreReply` | uplink transmissions and NAS-style replies, hugely simplified |
| `satellite` | phased array, onboard beam steering, `relay_uplink` checks | direct-to-cell satellite with an eNodeB on board |
| `ground` | `build_beam_plans`, `Gateway` | network operations centre (NOC) beam planning; gateway earth station |
| `phone` | satellite choice, timing advance, Doppler pre-compensation | GNSS-capable UE in Rel-17 NTN |
| `services` | `Service` trait, SMS and emergency services | carrier application services (SMS, emergency handling) |
| `core_network` | subscribers, toy auth, registration, path switch | 5G core / EPC (AMF-like registration, serving-node change) |
| `network` | wiring of the whole chain | the operator's end-to-end system |
| `scenario`, `main` | the 12-event script and its printout | a test plan / demo |

## Simplifications

1. Spherical, non-rotating Earth: ECI equals ECEF, so ground points are fixed in the inertial frame.
2. Circular orbits, two-body physics only.
3. The satellite decodes the uplink ("regenerative-style", as in public direct-to-cell systems). In Rel-17
   terms this is a transparent payload with the reference point at the satellite and common TA = 0; the
   gateway absorbs the feeder delay.
4. Only one-way service-link Doppler; no oscillator error; the phone knows its position exactly
   (perfect GNSS).
5. Thresholds marked "illustrative" (minimum elevation 25 deg, text -6 dB, voice 3 dB, 1.5 kHz frequency
   error, noise temperature 500 K and so on) are chosen for the story, not taken from a standard.
6. Authentication is a toy hash. It is NOT 5G-AKA and NOT secure.

Also deliberately left out: SGP4, Earth rotation, J2, RRC/NAS stacks, HARQ, scheduling, interference,
downlink, async and performance work. The only dependencies are `anyhow` and `thiserror`.

## Where the borrow checker bites

`Network` and `scenario` are shaped to avoid three classic errors (design notes in `docs/GRILL.md`, Q19).
Try undoing each one and read the compiler message.

1. A helper like `fn satellite(&self, id) -> &Satellite` borrows all of `self`. Calling `self.core.handle(..)`
   (which needs `&mut self.core`) while holding that reference is E0502. `Network::uplink` instead finishes the
   satellite step into an owned `RelayedFrame` and a `Copy` `StateVector`, so the borrow has ended before the core
   is touched.
2. A `Scenario` that owns both `events` and `network` and loops `for ev in &self.events { self.run_event(ev) }`
   is E0502 as well. That is why `scenario::events()` returns a separate `Vec<Event>`, and why
   `World::run_event` finds the phone by iterating `self.phones` directly: two disjoint fields can be borrowed
   at once, a `&self` method cannot.
3. Storing the `Phone`s inside `Network` would make `network.uplink(t, &phone, ..)` borrow a field of `self`
   (a shared borrow of the phone) while the method takes `&mut self`: E0502 again. Phones live outside
   `Network` and are passed as `&Phone`.

## Error layering

Each layer uses the tool that fits its job (GRILL Q16-Q18).

```
SmsError / EmergencyError --Box (ServiceError)--> CoreError::Service{#[source]}
LinkError  --#[from]--> NetworkError::Link
CoreError  --#[from]--> NetworkError::Core
NetworkError --anyhow::Error::from--> main   (.context(..) only where it adds a fact)
```

- Library errors are closed sets the caller matches on, so they are `thiserror` enums (`LinkError`, `CoreError`,
  `NetworkError`, `ConfigError`).
- Services are pluggable and their errors are open-ended, so they return
  `Box<dyn std::error::Error + Send + Sync>`. `SmsError` and `EmergencyError` live in `services.rs`, not
  `error.rs`, to keep that foreign-error boundary visible. `Send + Sync` is required: without it
  `NetworkError` would not convert into `anyhow::Error`.
- `main` only reports and adds context, so it uses `anyhow`. `{:#}` prints the whole chain.
- Context should say what was being attempted, not that it failed (the error already says that). `main` uses
  `.context("building the demo world")` on `scenario::build()`, which adds the "what". The per-event lines add
  no context: the `t=.. phone action` prefix already says what was attempted, and a constant
  "request failed" would only add noise to every line.
- Rule: a variant that has a source never repeats the source's text in its own message, otherwise `{:#}` prints
  it twice. A test checks this.
- Because `CoreError::Service` exposes the box through `#[source]`, `main` can still recover the concrete type:
  `err.chain().find_map(|e| e.downcast_ref::<EmergencyError>())`. That is how a refused emergency voice call
  triggers the emergency-text fallback. (`#[error(transparent)]` on that variant would not give the same chain.)

## Example output

Real output of `cargo run`:

```
D2D demo: phone -> satellite -> gateway -> core network (toy model)
Satellites:
  LEO-1 at 550 km, period 5730 s
  LEO-2 at 550 km, period 5730 s
Cells:
  cell-1 Kansas-West at 38.90°N 100.50°W
  cell-2 Nebraska at 41.50°N 100.00°W
Gateway: Colorado GW at 39.30°N 103.70°W
Beam plan:
  LEO-1 cell-1 0–180 s (beam 0)
  LEO-1 cell-2 0–180 s (beam 1)
  LEO-1 cell-2 180–210 s (beam 0)
  LEO-2 cell-1 330–570 s (beam 0)
  LEO-2 cell-2 360–570 s (beam 1)
  LEO-2 cell-2 570–600 s (beam 0)

t=20s farm attach -> OK registered | LEO-1 beam 0 cell-1 | el 60.2° 626 km | SNR 13.3 dB | Doppler +21.99 kHz (resid -8.2 Hz) | TA err 0.46 µs | delay 2.09+2.01 ms
t=30s cabin attach -> OK registered | LEO-1 beam 0 cell-1 | el 68.4° 588 km | SNR -2.6 dB | Doppler +16.30 kHz (resid -9.9 Hz) | TA err 0.34 µs | delay 1.96+1.98 ms
t=45s stranger attach -> ERR core network rejected the request: unknown subscriber 999990000000777
t=50s farm SMS -> OK delivered, receipt #1 | LEO-1 beam 0 cell-1 | el 81.4° 556 km | SNR 14.6 dB | Doppler +6.63 kHz (resid -11.7 Hz) | TA err 0.14 µs | delay 1.85+2.02 ms
t=70s cabin emergency call -> ERR core network rejected the request: emergency service refused the request: voice needs 3.0 dB SNR, link has -2.2 dB
   -> FALLBACK emergency text: OK delivered, receipt #1 | LEO-1 beam 0 cell-1 | el 81.0° 556 km | SNR -2.2 dB | Doppler -6.93 kHz (resid -11.7 Hz) | TA err 0.14 µs | delay 1.86+2.16 ms
t=100s stranger emergency call -> OK emergency connected to PSAP (toy) | LEO-1 beam 0 cell-1 | el 60.8° 622 km | SNR 13.6 dB | Doppler -21.59 kHz (resid -8.3 Hz) | TA err 0.45 µs | delay 2.08+2.55 ms
t=110s farm SMS -> ERR core network rejected the request: SMS service refused the request: message is 200 characters, limit is 160
t=130s hiker SMS -> ERR core network rejected the request: subscriber 310170000000004 is not registered
t=140s lisbon SMS -> ERR radio link failed: no satellite above 25° in view
t=240s farm SMS -> ERR radio link failed: no satellite above 25° in view
t=420s farm SMS -> OK delivered, receipt #2 (path switched from LEO-1) | LEO-2 beam 0 cell-1 | el 70.6° 580 km | SNR 14.1 dB | Doppler +11.75 kHz (resid -10.7 Hz) | TA err 0.24 µs | delay 1.94+1.88 ms
t=450s cabin SMS -> OK delivered, receipt #3 (path switched from LEO-1) | LEO-2 beam 0 cell-1 | el 74.8° 568 km | SNR -2.4 dB | Doppler -7.19 kHz (resid -11.4 Hz) | TA err 0.15 µs | delay 1.90+2.08 ms
```

Beam ids are the beam's index within one slot, so a cell can change beam id when another cell drops out of
that satellite's slot. That is why cell-2 appears as two runs per satellite in the beam plan.

Event 5 shows the point of the demo: the cabin's link is about -2.2 dB, enough for text (needs -6 dB) but not
voice (needs 3 dB), so the voice call fails and the text fallback succeeds. Event 11 shows a path switch: the
farm phone moves to LEO-2 and the core accepts it without re-authentication.

## Extend it

Roughly in order of difficulty:

1. A third satellite. Add an ephemeris and a `Satellite` in `scenario::build`; what does the beam plan do?
2. A SIB19 validity timer: let ephemerides expire and make phones that hold stale data fail.
3. A maximum number of beams per satellite in `build_beam_plans`. Which cell loses out, and how do you test it?
4. Earth rotation. `CircularOrbit::passing_over` is exact only for a non-rotating Earth; ground points must
   start to move, and so must the formula.
5. Beam-centre (network-side) Doppler compensation for unmodified phones. Back-of-envelope: a phone 10 km off
   the beam centre at zenith keeps roughly 870 Hz of residual. Does it still pass the 1.5 kHz check at 25 deg?
6. Real orbit propagation with SGP4 through the `sgp4` crate (it would be the one new dependency).

## Sources

- [S1] OpenAirInterface 5G NTN (UE derives TA from SIB19 + own position): https://www.eurecom.fr/publication/7315/download/comsys-publi-7315.pdf
- [S2] 5G NR NTN, early results (Rel-17 assumes GNSS UEs that pre-compensate TA and frequency; SIB19 contents): https://arxiv.org/pdf/2601.04882 ; Doppler estimation in NR NTN: https://arxiv.org/pdf/2108.07757
- [S3] 3GPP RAN1 NTN link-budget assumptions (UE 20 dBm, NF 9 dB): https://3gpp.org/ftp/TSG_RAN/WG1_RL1/TSGR1_104b-e/Inbox/drafts/8.15.1/First%20round/R1-2103907-Summary-2-%208.15.1%20Scenarios%20applicable%20to%20NB-IoTeMTC_V200.docx
- [S4] Doppler in direct-to-cell, beam-centre reference point and RLFs: https://arxiv.org/pdf/2611.11065
- [S5] Rohde & Schwarz, direct-to-cell technology (eNodeB on satellite, DL pre- / UL post-compensation): https://www.rohde-schwarz.com/ca/_258609.html
- [S6] MediaTek, WCM industry perspectives (onboard eNB option): https://i.mediatek.com/hubfs/MediaTek%20Assets/Pdfs/WCM_INDUSTRY_PERSPECTIVES-Rev3.pdf ; patent on beam-centre pre-compensation: https://patents.google.com/patent/US12119922
- [S7] Microwave Journal, phased arrays and LEO (cos^1.3 gives 3.9 dB at 60 deg): https://microwavejournal.com/articles/2646-the-influence-of-phased-array-antenna-systems-on-leo-satellite-constellations
- [S8] Projected-aperture scan loss term: https://arxiv.org/pdf/2611.15390
- [S9] TS 38.300 Rel-17 excerpt (transparent payload; common TA = RTT between RP and payload), via patent: https://image-ppubs.uspto.gov/dirsearch-public/print/downloadPdf/11856631
- [S10] RAN2 RACH summary (common TA 0 with RP at satellite, feeder RTT with RP at gateway): https://3gpp.org/ftp/TSG_RAN/WG2_RL2/TSGR2_113bis-e/Inbox/Drafts/%5BOffline-103%5D%5BNTN%5D%20RACH%20aspects%20(OPPO)/R2-2104362_%5BOffline-103%5D%5BNTN%5D%20RACH%20aspects_summary.doc
- [S11] RAN1 Rel-19, common TA for regenerative payload: https://3gpp.org/ftp/Meetings_3GPP_SYNC/RAN1/Inbox/drafts/9.11(NR_NTN%2C%20IoT_NTN)/common%20TA%20in%20a%20regenerative%20payload/R1-2409256.docx
- [S12] 3GPP SP-030239 (emergency calls without SIM; acceptance is national): https://www.3gpp.org/FTP/tsg_sa/TSG_SA/TSGS_20/Docs/PDF/SP-030239.pdf
- [S13] ECC Report 324 (limited service state): https://docdb.cept.org/download/3552
- [S14] GSMA NG.119: https://www.gsma.com/newsroom/wp-content/uploads/NG.119-V5.0.pdf
- [S15] Rust `sgp4` crate (not used; extend-it pointer): https://docs.rs/crate/sgp4/latest

The documents in `docs/` explain every design decision: `BRIEF.md` (the original brief), `GRILL.md` (decisions
with reasons and sources), `SPEC.md` (the final design and the expected numbers).
