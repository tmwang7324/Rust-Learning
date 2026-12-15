# Orchestration: d2d-demo

Spec: docs/SPEC.md (tickets: docs/TICKETS.md)
Batch start SHA: 88b74bd (plus the planning-docs commit that follows it)
Status: running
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
| T5 ground, phone | src/ground.rs, src/phone.rs | inline | T4 | todo |
| T6 services, core | src/services.rs, src/core_network.rs, src/error.rs, src/phone.rs | inline | T5 | todo |
| T7 network | src/network.rs, src/error.rs | inline | T6 | todo |

### Layer 3
| Ticket | Owns | Tests | Blocked by | Status |
|---|---|---|---|---|
| T8 scenario, binary | src/scenario.rs, src/main.rs, tests/scenario.rs | tests/scenario.rs | T7 | todo |
| T9 README | README.md, doc fixes | — | T8 | todo |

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
