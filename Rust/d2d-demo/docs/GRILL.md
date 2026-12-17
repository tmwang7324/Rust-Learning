# D2D demo: grill session

A skeptical senior review of `docs/BRIEF.md`. Each question ends with a decision and a one-line rationale.
The final design is in `docs/SPEC.md`. Where a number in the brief was wrong or ambiguous it is fixed here.

Numbers below were checked with a throwaway Python model of the same formulas (spherical Earth,
non-rotating, circular orbits, 550 km / 53°). Source list at the end; cited as [S1], [S2], ...

---

## A. Physics and architecture

### Q1. The brief says "3GPP Rel-17 NTN style", but the satellite decodes the uplink (checks SNR, timing, Doppler). Rel-17 NR NTN is a *transparent* (bent-pipe) payload: the gNB is on the ground behind the gateway. Which is it?
Both pictures exist publicly. Rel-17 specifies the transparent payload; the UE-specific TA covers the service link and a broadcast *common TA* covers the feeder link up to a reference point (RP). The RP can be at the satellite (common TA = 0) or at the gateway (common TA = feeder RTT) [S9][S10]. Regenerative payloads (gNB on board) are a Rel-19 topic [S11]. Public direct-to-cell systems for unmodified LTE phones put the eNodeB on the satellite [S5][S6].
**Decision: change.** Model the receiver checks *at the satellite* and say so plainly: "regenerative-style, like public direct-to-cell; in Rel-17 terms this is a transparent payload with the RP at the satellite and common TA = 0, and the gateway absorbs the feeder delay." One sentence in README, one doc comment on `relay_uplink`.

### Q2. Timing advance: is `TA = 2·d_pred/c` right, and what is the "timing residual"?
Yes. The phone receives downlink timing `d/c` late and must transmit early enough that the uplink lands on the satellite's grid, so TA is the round trip `2d/c` (≈ 3.67 ms at 550 km zenith). The arrival error at the satellite is `2·(d_true − d_pred)/c`. The brief never defined the residual.
**Decision: keep the formula, add the residual definition** `timing_residual_s = 2·d_true/c − burst.timing_advance_s` and compare `|residual|` against the cyclic prefix.

### Q3. Doppler sign and magnitude?
`doppler_hz = −range_rate/c · f` is correct (receding ⇒ negative). Magnitude at 1.9 GHz: up to ≈ ±40 kHz at 25° elevation, ≈ ±25 kHz at 55° (scenario values), 0 at zenith. That is larger than a 15 kHz subcarrier, which is why pre-compensation matters [S2].
**Decision: keep.** Phone sends at `−doppler_pred`; residual at the satellite is `doppler_true + freq_offset`. Document that only the one-way service-link Doppler is modelled.

### Q4. Do the injected errors (150 m along-track prediction error, 30 m onboard error) ever cause a failure?
No. Computed for every scenario event: timing residual ≤ 0.52 µs (CP is 4.69 µs), Doppler residual ≤ 12 Hz (limit 1.5 kHz), pointing error from 30 m at 550 km ≈ 0.003°. A learner will think the residual checks are dead code.
**Decision: keep the errors (they are realistic-sized and the point is "prediction is good enough"), and add unit tests that do fail**: an ephemeris with 20 km along-track error ⇒ `TimingOutsideCp`; a burst with no Doppler pre-compensation at t = 110 s (≈ −25 kHz) ⇒ `DopplerResidual`. Say this in README.

### Q5. Link budget: does the brief's "zenith SNR ≈ 15 dB" hold?
EIRP −7 dBW (23 dBm, power class 3, 0 dBi) − FSPL 152.83 dB (550 km, 1.9 GHz) + 36 dBi − 2 dB misc = −125.8 dBW. Noise: −228.6 + 10·log10(500) + 10·log10(1.08e6) = −141.28 dBW. SNR = 15.45 dB.
**Decision: keep.** Note: 3GPP's common NTN link-budget assumptions use a 20 dBm UE [S3]; we use 23 dBm (ordinary phone, PC3) and say so.

### Q6. "Slant ~1000 km + scan loss ≈ 7–8 dB" is ambiguous. Is it the loss or the resulting SNR? And is ~1000 km the minimum elevation case?
It is the resulting SNR, and ~1000 km is ≈ 30° elevation, not 25°. Correct numbers: 30° ⇒ slant 993 km, nadir/scan 52.9°, scan loss 2.85 dB, SNR ≈ 7.5 dB. 25° ⇒ slant 1124 km, scan 56.5°, scan loss 3.36 dB, SNR ≈ 5.9 dB.
**Decision: change** the sanity list in SPEC to these values.

### Q7. "Trees 16 dB at zenith ≈ −0.5 dB" — true for the cabin?
Only at beam centre. The cabin is ~10 km from the Kansas-West cell centre, so it sits ≈ 1° off boresight (−1.4 dB) and is never exactly at zenith. Scenario values: −2.2 to −2.7 dB.
**Decision: change** the expected cabin SNR to "≈ −2.5 dB (text OK, voice fails)". The story (text works, voice does not) still holds with margin on both sides (−6 and +3 dB).

### Q8. Phased-array model: is `peak − 12(θ/θ3dB)² + 13·log10(cos scan)` defensible?
Parabolic main lobe gives −3 dB at θ3dB/2: standard first-order approximation. `13·log10(cos)` is the `cos^1.3` element-pattern scan loss; Microwave Journal gives exactly 3.9 dB at 60° for k = 1.3 [S7]; pure projected-aperture `cos θ` would be 3 dB [S8]. 36 dBi with a 3° beam is consistent with `D ≈ 32400/θ²` ≈ 35.6 dBi.
**Decision: keep**, name the constant `SCAN_LOSS_EXPONENT = 1.3`, cite [S7]. The parabola is only valid inside the main lobe, which is all we evaluate (in-beam check first).

### Q9. Max scan 60° vs min elevation 25°: which one binds?
At 550 km, 25° elevation corresponds to a 56.5° nadir angle, so the scan limit never binds before the elevation limit. That is fine but a learner should know why `can_scan` never fails in the scenario.
**Decision: keep both checks**, document the relation, cover `can_scan` only in a unit test.

### Q10. Ignoring Earth rotation (ECI == ECEF): what breaks?
Ground points stay fixed in the inertial frame. Errors: ground tracks are shifted (no westward drift), and real Doppler gets a few hundred m/s of extra relative velocity. The `passing_over` formula `Ω = λ − Δλ` is only exact in this model (a rotating Earth needs `+ ω_E·t`). Every component (prediction, truth, phone) uses the same model, so the demo is self-consistent.
**Decision: keep**, list it first under "Simplifications", and put "add Earth rotation" as an extend-it exercise.

### Q11. `passing_over`: is the formula correct and what are its failure modes?
`sin u = sin φ / sin i`, `Δλ = atan2(cos i · sin u, cos u)`, `Ω = λ − Δλ`, `u0 = u − n·t_overhead` is correct for an ascending pass on a non-rotating Earth. It fails when `|φ| > i` (asin argument > 1), which must be a `ConfigError`, not a NaN.
**Decision: keep**, with `ConfigError::LatitudeNotReachable`, and a test that the computed orbit has elevation 90° ± 1e-6 at `t_overhead`.

### Q12. Phone-side pre-compensation (Rel-17) vs satellite beam-centre compensation (direct-to-cell for unmodified phones): should the demo do both?
Beam-centre compensation leaves a residual that grows with distance from the reference point; a public measurement study shows this drives cell changes through radio-link failures [S4], and vendors describe network-side pre/post-compensation [S5][S6]. Modelling both doubles the radio code.
**Decision: defer.** Phone-side only. Make "beam-centre compensation" an extend-it exercise with a back-of-envelope hint (10 km off-centre at zenith ≈ 870 Hz residual).

### Q13. Emergency calls without a valid SIM: realistic?
Yes. 3GPP requires the UE to support emergency calls without a SIM; whether the network accepts them is a national decision [S12]. Europe calls this limited service state [S13]; GSMA NG.119 repeats the requirement [S14].
**Decision: keep** "emergency allowed without registration", label it "limited service; national rules decide".

### Q14. Are the thresholds (text −6 dB, voice 3 dB, max frequency error 1.5 kHz, min elevation 25°, 500 K) sourced?
No. CP 4.69 µs (LTE normal CP), 1.08 MHz (6 PRB × 180 kHz) and 23 dBm (PC3) are standard LTE values. The rest are illustrative.
**Decision: keep the values, mark each one "illustrative" in the constants table** instead of inventing citations. 1.5 kHz is explained as "10% of the 15 kHz subcarrier spacing".

---

## B. Rust design

### Q15. Module named `core`: any problem?
Yes. A crate-root module called `core` collides with the built-in `core` crate in paths (`use core::fmt` becomes ambiguous) and confuses readers of macro expansions.
**Decision: change** to `core_network`.

### Q16. Error layering: thiserror in the lib, anyhow in main, `Box<dyn Error + Send + Sync>` from services. Is the mix justified or just a tour?
It is justified if each layer has a reason: the lib's own failures are closed sets the caller matches on (`thiserror` enums); services are *pluggable* and their errors are open-ended (boxed); main only reports and adds context (`anyhow`). `Send + Sync` is not decoration: without it `NetworkError` cannot convert into `anyhow::Error` with `?`.
**Decision: keep.** Put `SmsError`/`EmergencyError` in `services.rs`, not in `error.rs`, so the "foreign error" boundary is visible.

### Q17. `{:#}` on anyhow prints the whole chain. Won't wrapper variants print the inner message twice?
Yes, if a wrapper's Display includes `{0}` *and* `source()` returns the same error: `core network: not registered: not registered`.
**Decision: change.** Rule: a variant either has a fixed message and `#[source]`/`#[from]` (e.g. `#[error("core network rejected the request")] Core(#[from] CoreError)`), or is `#[error(transparent)]`. Never both `{0}` and a source. A test checks the `{:#}` string of one error has no repeated segment.

### Q18. Can main actually downcast the boxed `EmergencyError` through `anyhow` → `NetworkError` → `CoreError` → `Box<dyn Error>`?
Yes, provided `CoreError::Service` exposes the box via `#[source]` (thiserror returns the inner `&dyn Error`, whose concrete type is `EmergencyError`) and `NetworkError::Core` exposes `CoreError` via `#[from]`. `err.chain().find_map(|e| e.downcast_ref::<EmergencyError>())` then works. It does *not* work with `#[error(transparent)]` on `Service` in the same way the learner expects (the box becomes the Display, not a chain link).
**Decision: keep**, use `#[source]` on `Service`, and test the downcast both in a unit test (`Error::source`) and in the integration test (fallback happens).

### Q19. Ownership in `Network`: where will borrowck bite?
Three places: (a) a helper `fn satellite(&self, id) -> &Satellite` borrows *all* of `self`, so calling `self.core.handle(..)` (needs `&mut self.core`) while holding it is E0502; (b) a `Scenario` that owns both `events` and `network` and does `for ev in &self.events { self.run_event(ev) }` is E0502; (c) storing `Phone`s inside `Network` would force `&mut phone` and `&mut network` at once.
**Decision: change.** (a) finish the satellite step into an owned `RelayedFrame` before touching `core` (the borrow ends there); (b) `scenario::events()` returns a separate `Vec<Event>`; (c) phones live outside `Network` and are passed as `&Phone`. Each is called out in a doc comment, because explaining them is the learning goal.

### Q20. Determinism: anything random?
`HashMap` iteration order is randomised per process; `DefaultHasher` is deterministic in one build but its algorithm is not guaranteed across Rust versions.
**Decision: change.** `BTreeMap` for everything iterated (`subscribers`, `pending`, `contexts`, beam plans); `HashMap` only for the lookup-only service registry (teaches the difference). Seeded xorshift RNG. Tests never hard-code hash outputs. An integration test runs the binary twice and compares stdout.

### Q21. `NetworkOpsCenter::build_beam_plans` on a unit struct with no state?
A stateless unit struct is a Java habit.
**Decision: change** to a free function `ground::build_beam_plans`. Keep the name "NOC" in docs.

### Q22. Max beams per satellite in the plan builder?
With 2 cells it never binds and would be untested code.
**Decision: defer** (extend-it exercise).

### Q23. Plan slot validity: check elevation at the slot midpoint?
Elevation over one pass is unimodal, so the minimum over a slot is at an endpoint. Midpoint-only can schedule a beam whose satellite sets mid-slot.
**Decision: change.** Require predicted elevation ≥ min at both slot start and slot end.

### Q24. Units: `f64` everywhere — newtypes for metres/seconds/dB?
Newtypes for every unit would double the code and hide the maths.
**Decision: keep `f64`, enforce a suffix convention** (`_m`, `_s`, `_hz`, `_db`, `_dbw`, `_dbi`, `_deg`, `_rad`). Degrees at API boundaries, radians inside. Newtypes only for identifiers (`SatId`, `Imsi`, `CellId`).

### Q25. Edition 2024 and clippy traps?
`gen` is a reserved keyword in 2024 (so no `rng.gen()`); `impl Iterator` return types capture `&self` automatically (no `+ '_`); `clippy::new_without_default` fires on zero-argument `new()`; `too_many_arguments` fires at 8.
**Decision: keep 2024.** RNG method is `next_u64`; services derive `Default` instead of `new()`; no fn takes more than 6 arguments.

### Q26. Scope: 13 modules plus scenario for a ~1200-line budget?
Tight. Each module must stay small; the scenario must live in the library so tests can run it.
**Decision: keep the module list, add `scenario.rs`, drop max beams (Q22) and beam-centre compensation (Q12).** Budget per module in SPEC.

---

## Sources

- [S1] OpenAirInterface 5G NTN (UE derives TA from SIB19 + own position): https://www.eurecom.fr/publication/7315/download/comsys-publi-7315.pdf
- [S2] 5G NR NTN, early results (Rel-17 assumes GNSS UEs that pre-compensate TA and frequency; SIB19 contents): https://arxiv.org/pdf/2601.04882 ; Doppler estimation in NR NTN: https://arxiv.org/pdf/2108.07757
- [S3] 3GPP RAN1 NTN link-budget assumptions (UE 20 dBm, NF 9 dB): https://3gpp.org/ftp/TSG_RAN/WG1_RL1/TSGR1_104b-e/Inbox/drafts/8.15.1/First%20round/R1-2103907-Summary-2-%208.15.1%20Scenarios%20applicable%20to%20NB-IoTeMTC_V200.docx
- [S4] Doppler in direct-to-cell, beam-centre reference point and RLFs: https://arxiv.org/pdf/2611.11065
- [S5] Rohde & Schwarz, direct-to-cell technology (eNodeB on satellite, DL pre- / UL post-compensation): https://www.rohde-schwarz.com/ca/_258609.html
- [S6] MediaTek, WCM industry perspectives (onboard eNB option): https://i.mediatek.com/hubfs/MediaTek%20Assets/Pdfs/WCM_INDUSTRY_PERSPECTIVES-Rev3.pdf ; patent on beam-centre pre-compensation: https://patents.google.com/patent/US12119922
- [S7] Microwave Journal, phased arrays and LEO (cos^1.3 ⇒ 3.9 dB at 60°): https://microwavejournal.com/articles/2646-the-influence-of-phased-array-antenna-systems-on-leo-satellite-constellations
- [S8] Projected-aperture scan loss term: https://arxiv.org/pdf/2611.15390
- [S9] TS 38.300 Rel-17 excerpt (transparent payload; common TA = RTT between RP and payload), via patent: https://image-ppubs.uspto.gov/dirsearch-public/print/downloadPdf/11856631
- [S10] RAN2 RACH summary (common TA 0 with RP at satellite, feeder RTT with RP at gateway): https://3gpp.org/ftp/TSG_RAN/WG2_RL2/TSGR2_113bis-e/Inbox/Drafts/%5BOffline-103%5D%5BNTN%5D%20RACH%20aspects%20(OPPO)/R2-2104362_%5BOffline-103%5D%5BNTN%5D%20RACH%20aspects_summary.doc
- [S11] RAN1 Rel-19, common TA for regenerative payload: https://3gpp.org/ftp/Meetings_3GPP_SYNC/RAN1/Inbox/drafts/9.11(NR_NTN%2C%20IoT_NTN)/common%20TA%20in%20a%20regenerative%20payload/R1-2409256.docx
- [S12] 3GPP SP-030239 (emergency calls without SIM; acceptance is national): https://www.3gpp.org/FTP/tsg_sa/TSG_SA/TSGS_20/Docs/PDF/SP-030239.pdf
- [S13] ECC Report 324 (limited service state): https://docdb.cept.org/download/3552
- [S14] GSMA NG.119: https://www.gsma.com/newsroom/wp-content/uploads/NG.119-V5.0.pdf
- [S15] Rust `sgp4` crate (not used; extend-it pointer): https://docs.rs/crate/sgp4/latest
