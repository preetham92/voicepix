# VoicePix — Engineering Decision Log

Every non-trivial protocol or architecture decision is recorded here. Normative behavior belongs in the RFCs; this file records rationale and implementation consequences.

## DEC-0001 — Use a layered, PHY-agnostic protocol

**Date:** 2026-08-07  
**Status:** Accepted

**Context:** The viability of AFSK, PSK, chirp, or another modulation scheme is an empirical question.

**Decision:** Keep the PHY replaceable behind a narrow interface. Upper layers MUST NOT depend on a specific modulation algorithm.

**Consequence:** PHY candidates can be benchmarked independently without redesigning session or reliability logic.

## DEC-0002 — Use a platform-independent protocol core

**Date:** 2026-08-07  
**Status:** Accepted

**Decision:** `vtp-core` contains protocol logic only. Android, simulator, and PHY implementations depend on the core rather than the reverse.

## DEC-0003 — Resolve handshake glare using nonces

**Date:** 2026-08-07  
**Status:** Accepted

**Context:** Both endpoints may initiate simultaneously.

**Decision:** Use a deterministic nonce-based tie-break so compliant endpoints converge on one initiator/responder relationship.

**Reference:** RFC-0003 handshake/glare sections; DESIGN-REVIEW §1.1.

## DEC-0004 — Session ID widened to 32 bits

**Date:** 2026-08-07  
**Status:** Accepted

**Decision:** Session identity is derived from contributions from both handshake endpoints.

**Reference:** RFC-0003 §3; DESIGN-REVIEW §4.1/§4.2.

## DEC-0005 — Half-duplex is the safe default

**Date:** 2026-08-07  
**Status:** Accepted

**Context:** Acoustic/line echo cancellation may interfere with simultaneous data transmission.

**Decision:** Half-duplex is mandatory-to-support; full-duplex remains capability-gated and experimentally validated.

**Reference:** RFC-0003 duplex/turn-management sections.

## DEC-0006 — Redundant ACK state instead of ACK-of-ACK for normal traffic

**Date:** 2026-08-07  
**Status:** Accepted

**Context:** ACK packets can themselves be lost.

**Decision:** ACK/SACK information is restated redundantly so a lost control packet does not permanently stall the sender. Termination receives additional bounded handling.

**Reference:** RFC-0004 §6; DESIGN-REVIEW §8.1.

## DEC-0007 — Python for research, Rust for core implementation

**Date:** 2026-08-10  
**Status:** Accepted

**Decision:** Rust is the implementation language for the protocol core and systems components. Python is reserved for experiments, analysis, visualization, benchmarking, and research tooling. Kotlin will be used for the Android reference client.

**Consequence:** Protocol behavior remains portable while research iteration remains fast.
