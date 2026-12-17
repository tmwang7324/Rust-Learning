# Orchestration: d2d-demo

Spec: docs/SPEC.md (tickets: docs/TICKETS.md)
Batch start SHA: 88b74bd (plus the planning-docs commit that follows it)
Status: done (all layers built and confirmed clean by both reviewers)
Tests by: claude
Batch PR: none (user did not ask for a PR)
Codex review: off (user: no model council)
Review council: off (user). Review loop instead: Standards + Spec reviewers → implementer fixes → same reviewers confirm, until clean (max 3 rounds per layer).
Pauses: none (user asked for a fully autonomous run; agents answer the questions).

## Layers
The tickets are a strict chain and several share src/error.rs, so each layer has one implementer that works its tickets in order.

### Layer 1 (fixed point: d586bc1)
| Ticket | Owns | Tests | Blocked by | Status |
|---|---|---|---|---|
| T1 skeleton, ids, geo | src/lib.rs, src/main.rs, src/ids.rs, src/geo.rs, src/error.rs | inline #[cfg(test)] | none | done |
| T2 orbit | src/orbit.rs, src/error.rs | inline | T1 | done |
| T3 radio | src/radio.rs | inline | T2 | done |
| T4 messages, satellite | src/messages.rs, src/satellite.rs, src/ground.rs, src/services.rs, src/error.rs | inline | T3 | done |

### Layer 2 (fixed point: 250143b)
| Ticket | Owns | Tests | Blocked by | Status |
|---|---|---|---|---|
| T5 ground, phone | src/ground.rs, src/phone.rs | inline | T4 | done |
| T6 services, core | src/services.rs, src/core_network.rs, src/error.rs, src/phone.rs | inline | T5 | done |
| T7 network | src/network.rs, src/error.rs | inline | T6 | done |

### Layer 3 (fixed point: e35c130)
| Ticket | Owns | Tests | Blocked by | Status |
|---|---|---|---|---|
| T8 scenario, binary | src/scenario.rs, src/main.rs, tests/scenario.rs | tests/scenario.rs | T7 | done |
| T9 README | README.md, doc fixes | — | T8 | done |

## Review log

### Layer 1 (d586bc1..544d529)
| ID | Choice | Reason | Confirmed |
|---|---|---|---|
| S1 | fixed 544d529 (doc line only) | state precondition; no new constants | Standards reviewer, round 2 |
| S2 | leave | numbered steps help a learner; reviewer agreed | Standards reviewer, round 2 |
| P1 | fixed 544d529 | ordering test | Spec reviewer, round 2 |
| P2 | fixed 544d529 | §7 sanity test | Spec reviewer, round 2 |
| P3 | fixed 544d529 | non-finite altitude guard | Spec reviewer, round 2 |
Result: both axes CLEAN after round 2.

### Layer 2 (250143b..406a358)
| ID | Choice | Reason | Confirmed |
|---|---|---|---|
| S1, S2 | fixed d0a3f8a | shared test_util fixtures | Standards r2 |
| S3 + P2 | fixed d0a3f8a | exhaustive match in handle | Standards r2, Spec r2 |
| S4a | fixed d0a3f8a | hasher stability doc | Standards r2 |
| S4b | fixed d0a3f8a, then reverted 406a358 (overruled) | P5: GRILL Q20 keeps a lookup-only HashMap on purpose | Spec r3, Standards r3 |
| S5 | fixed d0a3f8a | Display in error text; SPEC updated (P7/S8) | both r3 |
| S6 | fixed d0a3f8a, then partly reverted 406a358 (overruled) | P6: T7 requires the borrow note in the doc comment | both r3 |
| S7 | fixed d0a3f8a | Debug hides sim_key | Standards r2 |
| S8 / P7 | fixed (SPEC.md wording) | code and spec agree on lowercase Display | both r3 |
| S9 | leave | `Payload::service_kind` is SPEC §6.6 API; exhaustiveness kept | Standards r3 |
| P1, P3, P4 | fixed d0a3f8a | pinned untested decisions | Spec r2 |
Result: both axes CLEAN after round 3.

### Layer 3 (e35c130..acaca04, plus doc nits after)
| ID | Choice | Reason | Confirmed |
|---|---|---|---|
| S1 + P3 | fixed 253245c | constant "request failed" context removed; `.context` shown on `scenario::build()`; SPEC §6.12 updated | both r2 |
| S2 | fixed 253245c | fallback prints `{:#}`; shared `print_ok`; `EMERGENCY_FALLBACK_TEXT` | Standards r2 |
| S3 | fixed 253245c + a68e0d4 | `ground::merge_runs` with tests; header reads uploaded plans (`Network::satellites`, approved after implementer blocked on a layer 2 file) | both r2 |
| S4, S7, P5 | fixed 253245c | README accuracy | both r2 |
| S5 | fixed 253245c | plain match in `run_and_print` | Standards r2 |
| S6 + P2 | fixed 253245c | §8 numbers asserted ±0.5; sat checks; FALLBACK OK asserted | both r2 |
| S8 | partly fixed; body type and "stranger" check left | judgement-call smells | Standards r2 |
| P1 | leave (size overage accepted, recorded in SPEC §10) | trimming would remove tests/docs; **open for the user** | Spec r2 |
| P4 | fixed (SPEC §6.14 listing) | additive scenario items | Spec r2 |
| P6 | no action | accepted deviations | Spec r1 |
| P7, P8, N1, N2 | fixed by orchestrator (docs only) | stale wording, diagram alignment, counts | not re-reviewed (docs-only) |
Result: both axes CLEAN after round 2.
