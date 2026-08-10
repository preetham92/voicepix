# VTP v0.1 — Adversarial Protocol Design Review

**Status:** Historical review  
**Purpose:** Identify load-bearing protocol defects before wire-format freeze.

## Executive Verdict

The layered architecture was judged sound, but the review identified a set of blocking issues concentrated around two themes: unresolved simultaneous-action races and unreliable control-plane behavior.

The review did not require a redesign of the layer model. Instead, the findings were incorporated into RFC-0003 and RFC-0004.

## 1. Race Conditions & Protocol Correctness

### 1.1 Handshake glare — BLOCKING

Both endpoints could initiate simultaneously. Without a tie-break, each could wait for a response to its own handshake.

**Recommendation:** deterministic nonce-based tie-break with collision handling.

### 1.2 Undefined out-of-order control packets — BLOCKING

The state diagrams did not define behavior for packets arriving in an unexpected state.

**Recommendation:** default-drop rule plus complete state × event transition tables.

### 1.3 Non-idempotent handshake retries — BLOCKING

A lost handshake acknowledgement could cause a retransmitted SESSION_INIT to be interpreted as a new session.

**Recommendation:** duplicate detection and idempotent acknowledgement.

## 2. Layer Separation

The Payload Type Tag in the fixed header was considered acceptable for efficiency provided lower layers treat it as opaque and L6 owns its interpretation.

## 3. Header Efficiency

The fixed header could become a substantial fraction of transmitted bytes at low MTUs. A formal overhead budget and field-width analysis were required before freezing the wire format.

The review also concluded that an 8-bit header CRC was too weak relative to the importance of the header and recommended 16 bits.

## 4. Session Identity and Replay

The 16-bit Session ID was considered too small and too dependent on one endpoint. The review recommended:

- 32-bit Session ID
- derivation from both handshake nonces
- handshake freshness/replay protection

## 5. Fragmentation Scalability

An 8-bit fragment count capped a logical payload at 255 fragments. The review recommended a standardized Logical Transfer ID / Part Index mechanism at the payload layer rather than an undocumented application convention.

## 6. Capability Negotiation

The original document did not define mandatory versus optional capability categories and did not make CAPS itself extensible.

**Recommendations:**

- explicit mandatory/optional rules
- endpoint REQUIRED flags
- TLV-encoded capabilities

## 7. Handshake Timing Bootstrap

Adaptive RTO requires an RTT sample, but the handshake occurs before such a sample exists.

**Recommendation:** define a conservative handshake timeout and/or an early timing probe.

## 8. ACK/NACK Reliability

ACK packets can themselves be lost. A naive ACK mechanism can waste bandwidth or stall the sender.

**Recommendation:** redundant/cumulative SACK state and bounded final-ack handling.

NACKs should not fire immediately on every out-of-order packet; a gap-persistence mechanism reduces false positives.

## 9. Half-Duplex Turn Signaling

The original half-duplex description mentioned turn signaling without defining it.

**Recommendation:** explicit TURN_YIELD mechanism and deterministic initial floor ownership.

## 10. Termination

Simultaneous FIN and lost FIN_ACK were unspecified.

**Recommendation:** symmetric-close short circuit plus bounded termination timeout.

## 11. Version Width

A 4-bit version field was considered tight for a long-lived standard.

**Recommendation:** use a full byte containing major/minor nibbles.

## 12. Security

Optional encryption created a downgrade surface unless an endpoint could explicitly require encryption. In-band key exchange also requires channel-time analysis because the voice channel is extremely bandwidth-constrained.

## 13. Blocking Changes Before Implementation

The review's blocking list was:

1. Handshake glare tie-break
2. Complete state × event tables
3. Idempotent handshake retries
4. Header overhead analysis
5. 32-bit Session ID derived from both nonces
6. Baseline replay freshness
7. Logical Transfer/Part chaining
8. Capability mandatory/optional semantics
9. TLV CAPS encoding
10. Handshake timeout bootstrap
11. Redundant/cumulative ACK state
12. Explicit half-duplex turn signaling
13. Symmetric-close and bounded termination

RFC-0003 and RFC-0004 were produced to resolve the session/reliability items from this review. The payload chaining item remains the subject of a planned RFC-0005.
