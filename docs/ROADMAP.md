# VoicePix — Development Roadmap

This roadmap follows the project blueprint and keeps protocol design ahead of implementation.

## Phase 0 — Research

**Objective:** Understand the constraints of voice-band transport.

Deliverables:
- Channel characterization
- Initial throughput/latency assumptions
- Research notes on AMR-NB/WB and EVS behavior

Exit criterion: enough empirical information to begin protocol/PHY experimentation.

## Phase 1 — Protocol

**Status: Complete**

Deliverables:
- PRD
- VTP specification v0.1
- Adversarial design review v0.1
- RFC-0003 Session Management v0.2
- RFC-0004 Reliability & Verification v0.2

Key resolved issues:
- Handshake glare
- Session ID sizing/derivation
- Replay freshness
- Capability negotiation
- Half-duplex turn signaling
- Symmetric/lost FIN handling
- ACK-loss recovery
- Sequence-number derivation
- Header overhead analysis
- Safety/liveness/deadlock arguments

## Phase 2 — Simulator

**Next implementation phase**

Deliverables:
- `vtp-simulator` virtual lossy channel
- Loss injection
- Reordering
- Duplication
- Corruption
- Seeded fuzzing
- Runtime invariant assertions
- End-to-end protocol traces

Exit criterion: zero invariant violations across the defined fuzz campaign.

## Phase 3 — Physical Layer

Deliverables:
- PHY interface implementation
- AFSK candidate
- PSK candidate
- Chirp candidate
- Channel simulation
- BER/PER comparison
- Throughput comparison

Exit criterion: modulation candidate selected with measured evidence.

## Phase 4 — Reference Library

Deliverables:
- Hardened `vtp-core`
- Complete unit suite
- Integration suite
- Public API documentation
- Stable versioned release

Exit criterion: tagged `vtp-core` release with all required tests passing.

## Phase 5 — Android Client

Deliverables:
- Android reference application
- Transfer UI
- Image selection
- VTP session integration
- PHY/audio integration

Exit criterion: two physical Android devices demonstrate a small transfer over a live call in a controlled setup.

## Phase 6 — Real Call Testing

Deliverables:
- Carrier/codec test matrix
- Real-call experiment logs
- Successful transfer evidence
- Failure analysis

Exit criterion: documented successful transfer on at least one real carrier/call configuration.

## Phase 7 — Optimization

Deliverables:
- FEC tuning
- Backoff tuning
- Modulation tuning
- Header-efficiency evaluation
- Throughput improvements

Exit criterion: measurable improvement against the Phase 6 baseline without regressions.

## Phase 8 — Deployment

Deliverables:
- Public release
- Reproducible artifacts
- Third-party implementer documentation
- Release notes

Exit criterion: an independent implementation can interoperate using published specifications.
