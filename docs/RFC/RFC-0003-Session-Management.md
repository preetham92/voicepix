# RFC-0003 — VTP Session Management

**Status:** Draft v0.2 (supersedes v0.1 §5–§9 for everything defined here) **Depends on:** VTP-spec-v0.1 (context/terminology), DESIGN-REVIEW-v0.1 (source of all resolved items below) **Companion document:** RFC-0004 — Reliability & Formal Verification (defines the Transfer-phase sub-state-machine and all cross-RFC formal properties) **Normative language:** MUST / MUST NOT / SHOULD / MAY per RFC 2119 conventions.

---

## 0. Scope and Method

RFC-0003 closes every session-layer (L5) gap the adversarial review flagged as **[BLOCKING]**, and formally specifies what v0.1 §6 left as "conceptual" diagrams. It covers everything from `SYNC` through `TERMINATING`/`CLOSED`, except the in-window DATA/ACK/NACK sub-machine, which lives in RFC-0004 because its lifecycle (continuous, per-packet) is architecturally distinct from session setup/teardown (once-per-connection) — consistent with v0.1 §3's own "Alternative C" layering rationale.

**Traceability table** (review item → resolution in this document):

| Review item Resolution Section                  |                                                                            |        |
| ----------------------------------------------- | -------------------------------------------------------------------------- | ------ |
| §1.1 Handshake glare                            | Nonce tie-break, deterministic                                             | §5     |
| §1.2 Undefined out-of-order control packets     | Default-drop rule + full per-state event tables                            | §7, §8 |
| §1.3 Non-idempotent handshake retry             | Attempt counter + duplicate-detection rule                                 | §6.3   |
| §4.1 16-bit Session ID undersized               | Widened to 32 bits, derived from both nonces                               | §3     |
| §4.2 No replay protection                       | Freshness-checked handshake (nonce-derived ID)                             | §3     |
| §5.1 No multi-transfer chaining                 | Noted as L6 concern, out of RFC-0003/0004 scope (flagged, not solved here) | §2.4   |
| §6.1 Mandatory/optional capabilities undefined  | Explicit table + per-endpoint REQUIRED flags                               | §4.1   |
| §6.2 CAPS not extensible                        | TLV encoding                                                               | §4.2   |
| §9.1/9.2 Half-duplex turn signaling unspecified | `TURN_YIELD` flag + default floor ownership                                | §11    |
| §10.1 Simultaneous/lost FIN                     | Symmetric-close short-circuit + bounded timeout                            | §12    |
| §12.1 4-bit version field tight                 | Widened to a full byte, major/minor nibbles                                | §2.2   |
| §13.1 Encryption downgrade attack               | Closed via §4.1's REQUIRED flag → RST, not downgrade                       | §4.1   |

---

## 1. Design Rule Governing All Tables Below

**Rule R1 (default-drop):** For any (state, incoming-packet-type) pair not explicitly listed in the tables of §7–§8, the receiving endpoint MUST drop the packet, MUST log the event as `unexpected_packet(state, type)`, and MUST NOT change state. This is identical in spirit to TCP RFC 9293's segment-arrival tables: rather than writing one row per (state × packet-type) combination — which would be true of a strict cross-product but adds no information beyond "everything not listed is dropped" — each state below enumerates its **valid** transitions plus any packet type that requires special *invalid*-case handling (duplicates, glare, RST). Every other packet type at that state resolves via R1. This makes R1 + the per-state tables jointly exhaustive over the full (state × event) space, satisfying the completeness requirement without a redundant 100+-row grid.

**Rule R2 (global CRC rule):** A packet whose Header CRC fails validation MUST be treated as if it never arrived — no state transition, no ACK/NACK, no log distinguishing it from channel noise (logging the *rate* of CRC failures is permitted/encouraged for diagnostics, but the packet itself carries no trustworthy state to log). This applies identically in **every** state, including `FAILED`/`CLOSED`, and is not repeated per-row below.

**Rule R3 (global RST rule):** A validated `RST` packet with a matching Session ID (once one has been established; pre-Session-ID `RST` is invalid and dropped per R1) forces an immediate transition to `FAILED` from **any** state except `CLOSED`/`FAILED` themselves (idempotent no-op there). This applies identically in every state and is not repeated per-row below.

---

## 2. Updated Control-Plane Header (v0.2)

The fixed packet header is revised as follows. Full mathematical justification (overhead ratios per MTU, per-field cost/benefit) is in **RFC-0004 §3**; this section defines the resulting *layout* only.

```
 Byte 0        Byte 1        Bytes 2-5         Bytes 6-7        Byte 8
+----+----+  +----+----+  +----+----+----+----+  +----+----+  +--------+
|VMaj|VMin|  |Type|Rsvd|  |     Session ID     |  |  Seq Num |  | Flags  |
| (4)| (4)|  | (4)| (4)|  |        (32)         |  |   (16)   |  |  (8)   |
+----+----+  +----+----+  +----+----+----+----+  +----+----+  +--------+

 Byte 9      Byte 10     Bytes 11-12    Byte 13      Bytes 14-15
+--------+  +--------+  +----+----+   +--------+   +----+----+
|FragIdx |  |FragTot |  | Payload Len |   |PayType |   | Header CRC |
|  (8)   |  |  (8)   |  |    (16)     |   |  (8)   |   |    (16)    |
+--------+  +--------+  +----+----+   +--------+   +----+----+

|                Payload (variable, ≤ negotiated MTU)              |
|                Payload CRC/FEC parity (variable)                 |

```

**Fixed header size: 16 bytes** (v0.1 was 12 bytes; the +4-byte cost is analyzed in RFC-0004 §3 and is a direct, itemized consequence of the four fixes below — it is not incidental growth).

### 2.1 Field-by-field changes from v0.1

| Field v0.1 v0.2 Reason  |                                  |                                              |                                                                                                                                                                                                                                                                                                                   |
| ----------------------- | -------------------------------- | -------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Version                 | 4 bits, shared byte with Type    | 8 bits, own byte: 4-bit major + 4-bit minor  | §12.1: 16 major-version slots judged too tight for a multi-decade-horizon protocol; major/minor split gives 16×16 signaling at the same 1-byte cost as a flat 8-bit field                                                                                                                                         |
| Packet Type             | 4 bits, shared byte with Version | 4 bits, own byte, 4 bits reserved            | Byte-aligns Version; the 4 reserved bits are available for a future extended type space without another header revision                                                                                                                                                                                           |
| Session ID              | 16 bits, initiator-generated     | 32 bits, derived from both endpoints' nonces | §4.1: closes both the collision-probability concern and (combined with nonce freshness) the replay-protection gap of §4.2                                                                                                                                                                                         |
| Header CRC              | 8 bits                           | 16 bits                                      | §3.2: header corruption is more dangerous than payload corruption (misfiled fragments/sequence numbers) per v0.1's own risk ranking, yet was protected by a *weaker* CRC than the payload default — this was backwards and is now corrected                                                                       |
| Payload Type Tag        | 8 bits, L3-validated             | 8 bits, **opaque at L3**                     | §2.1: L3 MUST treat this field as an uninterpreted byte it forwards without range-checking. L3's only obligation is "this byte exists." All meaning is owned by L6. This is a **normative rule**, not a suggestion: an L3 implementation that rejects an unrecognized-but-well-formed tag value is non-compliant. |
| Flags                   | 8 bits                           | 8 bits, two new assignments                  | Bit 4 = `TURN_YIELD` (§11), Bit 5 = `SYMMETRIC_CLOSE` (§12). Bits 6–7 remain reserved.                                                                                                                                                                                                                            |

Sequence Number, Frag Index/Total, and Payload Length are unchanged in width; their justification is re-derived (not merely re-asserted) in RFC-0004 §2 per §5.2's recommendation.

### 2.2 Backward-compatibility note

Per v0.1 §15's policy, this is a **major** version bump (12→16 byte header, wire-incompatible), justified because §14's summary explicitly gates blocking items on "before wire format is frozen." No code has been written yet (per the stated project sequencing), so this is the correct and only time to take this cost.

### 2.3 Payload Type Tag opaqueness in practice

Concretely: an L3 parser validates only that the byte is present and that Payload Length is consistent with the packet's actual size. It performs no bounds-check, no registry lookup, and no rejection based on the tag's numeric value, ever — including values outside today's registered range. Registry validation (does this tag correspond to a payload type this endpoint's L6 actually supports) happens exclusively at L6, after the packet has already been accepted at L3/L4.

### 2.4 Note on §5.1 (multi-transfer chaining)

The review's Logical Transfer ID / Part Index concept is an **L6 payload-envelope** field, not an L3/L4/L5 field, and is therefore out of scope for RFC-0003 and RFC-0004 (which cover L5 and L4 respectively). It is flagged here only so it is not mistaken for "solved" — it remains an open item for a future RFC-0005 (Payload Envelope) before `vtp-core` is considered feature-complete relative to the review's full gating list.

---

## 3. Session ID Derivation and Handshake Freshness

Each endpoint generates a locally-random 32-bit **nonce** at the start of the handshake:

- Initiator generates `nonce_I`, sends it in `SESSION_INIT`'s payload.
- Responder generates `nonce_R`, sends it in `SESSION_ACK`'s payload, together with the derived Session ID.

**Derivation:**

```
session_id = FNV1a32(nonce_I || nonce_R)   // bytes, big-endian concatenation

```

FNV-1a 32-bit is chosen deliberately over a cryptographic hash: v0.1 §16 explicitly does not mandate any cryptographic primitive in the baseline (unauthenticated) profile, and this derivation is **not** a security mechanism — it is a collision-avoidance and staleness-detection mechanism only, exactly as the review's §4.2 recommendation (2) scoped it ("freshness-checked handshake is cheap and closes the worst of this at the point of entry... baseline protocol should not be trivially replay-attackable even before anyone opts into encryption"). Endpoints that negotiate the optional HMAC/encryption profile (v0.1 §16) get real cryptographic replay protection on top of this; this derivation is the always-on floor, not the ceiling.

**Why this closes both §4.1 and §4.2 together:**

- **Collision (§4.1):** the ID space is now a full 32 bits (\~4.3 billion), and — critically — it is a function of *two* independently-generated random values rather than one side's generator alone, so an attacker or a buggy peer cannot predict or replay a valid-looking Session ID from observing only its own traffic.
- **Replay/staleness (§4.2):** because the Session ID cannot be known until *both* nonces have been exchanged, a captured/replayed `SESSION_INIT` from a stale or prior session cannot produce a Session ID collision with a live session started after it — the new session's ID depends on a freshly-generated `nonce_R` the replayer never saw. A replayed old `SESSION_INIT` at best restarts a *new* handshake attempt from scratch (bounded by the retry limit in §9, harmless), it cannot be mistaken for continuation of an existing session.

This is deliberately the "(2) at minimum, unconditionally" option from the review — full per-packet nonce/counter replay protection (their option 1) is deferred to the optional security profile, consistent with the review's own recommendation not to gold-plate the unauthenticated baseline.

---

## 4. Capability Negotiation

### 4.1 Mandatory/optional table

| Category Default mandatoriness Per-endpoint `REQUIRED` override allowed? Failure action if unmet  |                                                  |                                                                                                         |                                                                                                                                                      |
| ------------------------------------------------------------------------------------------------- | ------------------------------------------------ | ------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------- |
| Protocol Version                                                                                  | Mandatory                                        | No (always mandatory)                                                                                   | `RST(VERSION_INCOMPATIBLE)`                                                                                                                          |
| FEC scheme                                                                                        | Mandatory                                        | No (always mandatory — v0.1 §1 defines the channel as unreliable without it; there is no safe fallback) | `RST(NO_COMMON_FEC)`                                                                                                                                 |
| MTU                                                                                               | Mandatory, min-negotiated                        | No                                                                                                      | `RST(NO_COMMON_MTU)` — reachable only if an endpoint advertises a malformed/zero MTU, since two positive MTU proposals always have a defined minimum |
| Duplex mode                                                                                       | Has a safe mandatory default (half-duplex, §11)  | No                                                                                                      | Never fatal — falls back to half-duplex                                                                                                              |
| Compression                                                                                       | Optional                                         | No                                                                                                      | Falls back to `NONE`                                                                                                                                 |
| Encryption                                                                                        | Optional                                         | **Yes**                                                                                                 | If either side sets `REQUIRED` and the intersection can't satisfy it: `RST(ENCRYPTION_REQUIRED_UNMET)` — never silently downgraded (closes §13.1)    |
| Payload types                                                                                     | Mandatory (raw-binary baseline always supported) | No                                                                                                      | `RST(NO_COMMON_PAYLOAD_TYPE)` — reachable only if intersection excludes even the mandatory raw-binary baseline                                       |

This is both (1) and (2) from the review's §6.1 recommendation: a sane hardcoded default mandatoriness table, **plus** a per-endpoint `REQUIRED` bit (currently only meaningful for Encryption, but the mechanism is generic and any category could set it in a future minor version without a header change, since it lives in the TLV payload, not the fixed header).

### 4.2 TLV-encoded `CAPS` payload

```
CAPS payload = sequence of:
  category_id : uint8
  required    : bit (1)
  length      : uint7          // 0-127 bytes of value
  value       : bytes[length]

```

An endpoint receiving a `category_id` it does not recognize MUST skip `length` bytes and continue parsing the remaining TLVs — it MUST NOT treat an unknown category as an error. This is what makes the negotiation mechanism itself extensible (closing §6.2's "ironic single point of failure": the escape-hatch mechanism no longer needs a breaking change to add a category).

`CAPS_ACK` uses the same TLV structure to echo the agreed value per category (not the full original advertisement).

---

## 5. Handshake Glare Resolution

**Trigger:** both endpoints independently transmit `SESSION_INIT` before either has received the other's, and each subsequently receives a `SESSION_INIT` while itself in `HANDSHAKE_WAIT`.

**Rule:** compare `nonce_I` (the receiving endpoint's own nonce, already sent) against the nonce carried in the just-received `SESSION_INIT`.

1. **Higher nonce wins the initiator role.** The winner discards nothing and simply continues waiting in `HANDSHAKE_WAIT` for a `SESSION_ACK` — the loser's next action (below) will produce one.
2. The **loser** (lower nonce) reinterprets the peer's `SESSION_INIT` as sufficient to proceed: it transitions directly into responder role, generates its own `nonce_R`, computes `session_id`, and replies with `SESSION_ACK` exactly as it would have if it had never sent its own `SESSION_INIT` at all. Its own previously-transmitted `SESSION_INIT` is simply superseded — no explicit withdrawal packet is needed, because the winner will simply see a valid `SESSION_ACK` arrive and complete the handshake normally, and the loser's stale outbound `SESSION_INIT` (if still in flight) will be answered by the winner as an ordinary duplicate per §6.3, which is idempotent and harmless.
3. **Exact nonce equality** (probability ≈ 1/2³² per glare event, i.e. astronomically unlikely but not impossible, and the spec MUST NOT leave it undefined per the review's completeness requirement): fall back to comparing a lexicographically-ordered, spec-defined per-device stable identifier (e.g., a hash of hardware/install ID, already assumed to exist for other purposes at the application layer). If that identifier is *also* equal — which cannot happen between two genuinely distinct devices — both endpoints MUST transition to `FAILED` with reason `GLARE_UNRESOLVABLE` and require the application layer to restart the transfer attempt (this branch is unreachable in practice but is specified so no input sequence produces undefined behavior, per requirement #10).

This is recommendation (1) from review §1.1, matching Bluetooth's role-swap resolution pattern.

---

## 6. Retry and Idempotency Rules for Handshake Packets

### 6.1 Attempt counter

`SESSION_INIT`'s payload carries an `attempt_counter: uint8`, incremented by the initiator on each retry of the *same* handshake attempt (i.e., same `nonce_I`). It is **not** incremented on a genuinely fresh attempt (new `nonce_I`, e.g. after an explicit `RST` or after the application restarts the transfer).

### 6.2 Duplicate detection

The responder distinguishes:

- **Same-attempt retry:** incoming `SESSION_INIT` has the same `nonce_I` as one already answered. Responder MUST re-transmit the *exact same* previously-sent `SESSION_ACK` (same `nonce_R`, same derived `session_id`) rather than generating new state. This is the review's §1.3 mandatory baseline.
- **Fresh attempt:** different `nonce_I` while responder still holds state from a prior attempt with the same peer. Only valid if the prior attempt is known-dead (responder is in `FAILED` or `CLOSED` for that prior session, or received an explicit `RST`). If the responder is still actively in `HANDSHAKE_RESPOND`/`NEGOTIATING_RESPOND`/`TRANSFER_ACTIVE` for a prior live session with this peer, a differently-nonced `SESSION_INIT` is treated as **glare** with the *existing* session (§5's rule applies, comparing existing `nonce_R`-derived state against the new `nonce_I`), not as an automatic fresh restart — this prevents an errant duplicate initiator from tearing down a healthy live session.

### 6.3 Idempotency of `SESSION_ACK`

Symmetrically, an initiator receiving a `SESSION_ACK` that echoes a `session_id` it has already accepted (i.e., a duplicate ACK, likely because its own retransmitted `SESSION_INIT` triggered a second responder reply before the first reply's effect was needed) MUST treat it as a no-op confirmation, not as new state — it simply cancels any pending retransmission timer if one is still running and remains in (or proceeds to, if this is the first arrival) `NEGOTIATING`.

---

## 7. Sender/Initiator Session-State Transition Table

States: `IDLE → SYNC_TX → HANDSHAKE_WAIT → NEGOTIATING → TRANSFER_ACTIVE (opaque, see RFC-0004) → TERMINATING → CLOSED`, with `FAILED` reachable from every non-terminal state.

| State Event Action Next State  |                                                                         |                                                                                                     |                                                                                                                                        |
| ------------------------------ | ----------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------- |
| `IDLE`                         | `ev_user_start`                                                         | Transmit `SYNC` preamble                                                                            | `SYNC_TX`                                                                                                                              |
| `SYNC_TX`                      | `ev_sync_lock_confirmed` (peer's L2 reports lock)                       | Generate `nonce_I`, transmit `SESSION_INIT{nonce_I, attempt_counter=0}`, start handshake timer (§9) | `HANDSHAKE_WAIT`                                                                                                                       |
| `SYNC_TX`                      | `to_SYNC` (lock not confirmed within bound)                             | Retransmit `SYNC` preamble, up to retry limit (§9)                                                  | `SYNC_TX` (or `FAILED` if exhausted)                                                                                                   |
| `HANDSHAKE_WAIT`               | `rx_SESSION_ACK`, fresh (new `session_id`)                              | Cancel handshake timer, adopt `session_id`, transmit `CAPS`, start negotiation timer                | `NEGOTIATING`                                                                                                                          |
| `HANDSHAKE_WAIT`               | `rx_SESSION_ACK`, duplicate (matches already-accepted `session_id`)     | No-op per §6.3                                                                                      | `NEGOTIATING` (unchanged if already there; ignored if this is genuinely the first accept, which is the normal case, not a "duplicate") |
| `HANDSHAKE_WAIT`               | `rx_SESSION_INIT` (glare)                                               | Apply §5 tie-break                                                                                  | `HANDSHAKE_WAIT` (winner, unchanged) or responder-role transition (loser)                                                              |
| `HANDSHAKE_WAIT`               | `to_HANDSHAKE` (timeout)                                                | Increment `attempt_counter`, retransmit `SESSION_INIT`, restart timer                               | `HANDSHAKE_WAIT` (or `FAILED` if retry limit exhausted, §9)                                                                            |
| `NEGOTIATING`                  | `rx_CAPS_ACK`, fresh                                                    | Cancel negotiation timer, adopt agreed capability set                                               | `TRANSFER_ACTIVE` (enters RFC-0004 sub-machine; initial floor per §11)                                                                 |
| `NEGOTIATING`                  | `rx_CAPS_ACK`, duplicate                                                | No-op                                                                                               | `TRANSFER_ACTIVE` (unchanged)                                                                                                          |
| `NEGOTIATING`                  | `rx_RST` (peer found empty mandatory-category intersection)             | — (R3 applies)                                                                                      | `FAILED`                                                                                                                               |
| `NEGOTIATING`                  | `to_NEGOTIATION` (timeout)                                              | Retransmit `CAPS`, restart timer                                                                    | `NEGOTIATING` (or `FAILED` if retry limit exhausted)                                                                                   |
| `TRANSFER_ACTIVE`              | transfer complete (signal from RFC-0004 sub-machine) or `ev_app_cancel` | Transmit `FIN`, start termination timer (§12)                                                       | `TERMINATING`                                                                                                                          |
| `TRANSFER_ACTIVE`              | `rx_FIN` (peer-initiated early close)                                   | Transmit `FIN_ACK`, abandon in-flight window                                                        | `CLOSED`                                                                                                                               |
| `TERMINATING`                  | `rx_FIN_ACK`                                                            | —                                                                                                   | `CLOSED`                                                                                                                               |
| `TERMINATING`                  | `rx_FIN` (symmetric close, §12)                                         | Treat as sufficient confirmation, do not wait for `FIN_ACK`                                         | `CLOSED`                                                                                                                               |
| `TERMINATING`                  | `to_TERMINATING` (timeout)                                              | Retry `FIN` up to bound, then force-close (§12)                                                     | `TERMINATING` (or `CLOSED` if bound reached)                                                                                           |
| any non-terminal state         | `rx_RST` (matching session)                                             | — (R3)                                                                                              | `FAILED`                                                                                                                               |
| any state                      | header CRC failure                                                      | — (R2)                                                                                              | unchanged                                                                                                                              |
| any state                      | packet type not listed above for that state                             | — (R1, log + drop)                                                                                  | unchanged                                                                                                                              |

---

## 8. Receiver/Responder Session-State Transition Table

States: `IDLE → SYNC_DETECTED → HANDSHAKE_RESPOND → NEGOTIATING_RESPOND → TRANSFER_ACTIVE (opaque) → TERMINATING → CLOSED`, with `FAILED` reachable from every non-terminal state.

| State Event Action Next State  |                                                                                                 |                                                                                           |                                                                                                                    |
| ------------------------------ | ----------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------ |
| `IDLE`                         | `ev_sync_preamble_rx`                                                                           | Lock L2 to preamble, transmit sync-confirmation                                           | `SYNC_DETECTED`                                                                                                    |
| `SYNC_DETECTED`                | `rx_SESSION_INIT`, first-seen `nonce_I`                                                         | Generate `nonce_R`, derive `session_id` (§3), transmit `SESSION_ACK{nonce_R, session_id}` | `HANDSHAKE_RESPOND`                                                                                                |
| `HANDSHAKE_RESPOND`            | `rx_SESSION_INIT`, same-attempt duplicate (§6.2)                                                | Re-transmit identical previous `SESSION_ACK`                                              | `HANDSHAKE_RESPOND` (unchanged)                                                                                    |
| `HANDSHAKE_RESPOND`            | `rx_SESSION_INIT`, different `nonce_I` while this session is still live                         | Apply §5 glare rule against the live session's own `nonce_R`                              | per §5 outcome                                                                                                     |
| `HANDSHAKE_RESPOND`            | `rx_CAPS`, matching `session_id`                                                                | Compute intersection per §4.1; if all mandatory categories satisfied, transmit `CAPS_ACK` | `NEGOTIATING_RESPOND`                                                                                              |
| `HANDSHAKE_RESPOND`            | `rx_CAPS`, mandatory-category intersection empty                                                | Transmit `RST(reason)`                                                                    | `FAILED`                                                                                                           |
| `NEGOTIATING_RESPOND`          | `rx_CAPS`, duplicate (retransmitted because original `CAPS_ACK` was lost)                       | Re-transmit identical previous `CAPS_ACK`                                                 | `NEGOTIATING_RESPOND` (unchanged)                                                                                  |
| `NEGOTIATING_RESPOND`          | `rx_DATA` (first data-bearing packet, or `rx_TURN_YIELD`-flagged packet granting floor per §11) | Enter RFC-0004 sub-machine as receiver                                                    | `TRANSFER_ACTIVE`                                                                                                  |
| `TRANSFER_ACTIVE`              | transfer complete signal / `rx_FIN`                                                             | Transmit `FIN_ACK`                                                                        | `TERMINATING` → `CLOSED` (single-round for the pure responder-receives-FIN-first case; see §12 for symmetric case) |
| `TRANSFER_ACTIVE`              | `ev_app_cancel`                                                                                 | Transmit `FIN`                                                                            | `TERMINATING`                                                                                                      |
| `TERMINATING`                  | `rx_FIN_ACK`                                                                                    | —                                                                                         | `CLOSED`                                                                                                           |
| `TERMINATING`                  | `rx_FIN` (symmetric close)                                                                      | Treat as sufficient confirmation                                                          | `CLOSED`                                                                                                           |
| `TERMINATING`                  | `to_TERMINATING`                                                                                | Retry, then force-close                                                                   | `TERMINATING` (or `CLOSED`)                                                                                        |
| any non-terminal state         | `rx_RST` (matching session)                                                                     | — (R3)                                                                                    | `FAILED`                                                                                                           |
| any state                      | header CRC failure                                                                              | — (R2)                                                                                    | unchanged                                                                                                          |
| any state                      | packet type not listed above for that state                                                     | — (R1)                                                                                    | unchanged                                                                                                          |

---

## 9. Timeout and Retry Behavior — Session-Layer States

| State / packet Timeout basis Default value Retry limit On exhaustion  |                                                                                                                                                                                              |                                                                                                                                |                                                                                                                                                                                                                                                        |                                                                                                                                                    |
| --------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------- |
| `SYNC_TX` (awaiting lock)                                             | Fixed, conservative (no RTT sample exists yet — §7.1 bootstrap problem)                                                                                                                      | Spec-mandated constant, TBD from channel characterization; MUST be independently configurable from the adaptive RTO used later | `N_sync` (capability-independent, spec constant, e.g. 3)                                                                                                                                                                                               | `FAILED(SYNC_TIMEOUT)`                                                                                                                             |
| `HANDSHAKE_WAIT` (awaiting `SESSION_ACK`)                             | Fixed, conservative — same bootstrap constraint as above; MAY be seeded by an RTT probe carried on the `SYNC` exchange itself (v0.1 §7.1 recommendation 2) if the PHY exposes timestamp-echo | Spec-mandated constant                                                                                                         | `N_handshake` (spec constant, e.g. 5 — generous because handshake failure is maximally expensive to the user, per §7.1's "hangs before it starts" failure mode)                                                                                        | `FAILED(HANDSHAKE_TIMEOUT)`                                                                                                                        |
| `NEGOTIATING` (awaiting `CAPS_ACK`)                                   | Adaptive, seeded from the handshake RTT sample now available                                                                                                                                 | RTO formula per RFC-0004 §5                                                                                                    | `N_negotiation` (spec constant, e.g. 5)                                                                                                                                                                                                                | `FAILED(NEGOTIATION_TIMEOUT)`                                                                                                                      |
| `TERMINATING` (awaiting `FIN_ACK`)                                    | Adaptive                                                                                                                                                                                     | RTO formula per RFC-0004 §5                                                                                                    | `N_fin` (spec constant, e.g. 3 — deliberately short: per §10.1, "a protocol advertised for millions of devices cannot have any state with no defined maximum duration," and termination delay directly blocks the user from reusing the voice channel) | Force-close to `CLOSED` locally (**not** \`FAILED\*\* — a stalled goodbye is not a session error; the transfer already completed or was cancelled) |

All retry counters above are **per-attempt**, reset only on a state transition, never accumulated across the whole session lifetime — this prevents a slow-but-eventually-successful handshake from artificially exhausting a later phase's budget.

---

## 10. Recovery Behavior — Session-Layer Packet-Loss Scenarios

| Lost packet Detected by Recovery                                                                      |                                                                                                                                                                 |                                                                                                                                                                                                                                                                                    |
| ----------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `SYNC` (initiator's)                                                                                  | `to_SYNC` at initiator                                                                                                                                          | Retransmit per §9                                                                                                                                                                                                                                                                  |
| Sync-confirmation (responder's)                                                                       | Same `to_SYNC` timer (initiator can't distinguish "my SYNC was lost" from "their confirmation was lost" — both manifest identically as no lock-confirmed event) | Retransmit `SYNC`; harmless even if original was received, since sync preambles are stateless and idempotent by construction                                                                                                                                                       |
| `SESSION_INIT`                                                                                        | `to_HANDSHAKE` at initiator                                                                                                                                     | Retransmit with incremented `attempt_counter` (§6.1); responder recognizes as same-attempt duplicate and re-acks (§6.2) — **not** a fresh session                                                                                                                                  |
| `SESSION_ACK` (this is the scenario §1.3 specifically flags — original `SESSION_INIT` *was* received) | `to_HANDSHAKE` at initiator (indistinguishable from "SESSION\_INIT lost" at the initiator's vantage point)                                                      | Initiator retransmits `SESSION_INIT` (same `nonce_I`, incremented counter); responder recognizes the duplicate and re-sends the **identical** original `SESSION_ACK` rather than creating a second session context — this is precisely what closes §1.3                            |
| `CAPS`                                                                                                | `to_NEGOTIATION` at initiator                                                                                                                                   | Retransmit; responder re-computes (deterministically identical) intersection and re-acks                                                                                                                                                                                           |
| `CAPS_ACK`                                                                                            | `to_NEGOTIATION` at initiator                                                                                                                                   | Retransmit `CAPS`; responder recognizes duplicate `CAPS` (same content, same `session_id`, already-negotiated) and re-sends the identical previous `CAPS_ACK`, per §8's `NEGOTIATING_RESPOND` duplicate row                                                                        |
| `FIN`                                                                                                 | `to_TERMINATING` at the FIN-sender                                                                                                                              | Retransmit, bounded (§9)                                                                                                                                                                                                                                                           |
| `FIN_ACK`                                                                                             | `to_TERMINATING` at the FIN-sender                                                                                                                              | Retransmit `FIN`; peer (already in its own post-FIN state) recognizes duplicate and re-sends `FIN_ACK` — if peer has already fully closed and discarded state, retransmitted `FIN`s simply go unanswered until the sender's own bound is reached and it force-closes locally (§12) |
| Simultaneous `SESSION_INIT` (glare)                                                                   | N/A — not a loss scenario                                                                                                                                       | §5                                                                                                                                                                                                                                                                                 |
| Simultaneous `FIN` (symmetric close)                                                                  | N/A — not a loss scenario                                                                                                                                       | §12                                                                                                                                                                                                                                                                                |

Every row above resolves to a **bounded** number of retries followed by a **defined terminal state** (`FAILED` or `CLOSED`) — there is no session-layer state with an unbounded or undefined wait, which is the direct target of review item #10 and is proven formally in RFC-0004 §10.

---

## 11. Half-Duplex Turn Signaling

**Mechanism (closes §9.1):** the `TURN_YIELD` flag (header Flags bit 4, §2.1) is attached to the **last** packet of a transmission burst. Receiver-side rule: the floor (permission to transmit) passes to the receiving endpoint only upon successfully validating (CRC-passing) a packet with `TURN_YIELD` set. The current floor-holder MUST NOT transmit again until either (a) it receives the far end's own `TURN_YIELD`-flagged packet, or (b) a bounded silence-timeout elapses with the floor never explicitly reclaimed (recovery path for a lost `TURN_YIELD` packet — treated the same as any other lost-control-packet case: the silence-timeout functions as the retry trigger, and the floor-holder retransmits its last burst's final packet with `TURN_YIELD` set again).

**Default floor ownership (closes §9.2):** the **initiator** (the role that "won" §5's tie-break, or the sole initiator in the non-glare case) holds the floor first, immediately upon entering `TRANSFER_ACTIVE`. This is free — it reuses the tie-break mechanism §1.1/§5 already requires to exist, rather than inventing a second one, per the review's explicit recommendation.

**Full-duplex mode:** when negotiated (§4.1, capability-gated), `TURN_YIELD` is not used at all — both directions run independent sequence spaces and independent floor-free transmission, per v0.1 §11.1. The flag bit is simply never set in this mode and MUST be ignored by receivers if set (defensive; should not occur from a spec-compliant sender).

---

## 12. Termination

**Symmetric-close short-circuit (closes §10.1a):** an endpoint that has already transmitted its own `FIN` and subsequently receives a `FIN` from the peer (rather than a `FIN_ACK`) MUST treat that incoming `FIN` as sufficient confirmation of mutual close and transition directly to `CLOSED`, setting the `SYMMETRIC_CLOSE` flag (Flags bit 5) on no further packet (no reply is needed — both sides now independently reach `CLOSED` via the same rule, without requiring a third round trip). This resolves the case where both endpoints naturally decide to close at once after transfer completion.

**Bounded termination (closes §10.1b):** `TERMINATING` MUST NOT be an unbounded wait. Per §9's `N_fin` retry bound, an endpoint that has retried `FIN` `N_fin` times without receiving `FIN_ACK` or a symmetric `FIN` MUST force-close locally, transitioning to `CLOSED` unilaterally. This accepts the (low, bounded) risk that the far end genuinely never received notice of close, in exchange for the hard guarantee that no endpoint's application-visible session state can hang indefinitely — directly satisfying "a protocol advertised for millions of devices cannot have any state with no defined maximum duration."

---

## 13. Session-Layer Invariants

These hold at every point in every session-layer state, for a spec-compliant implementation (cross-referenced and extended with transfer-layer invariants in RFC-0004 §9):

- **INV-S1 (Session ID stability):** once `session_id` is adopted (both `HANDSHAKE_WAIT`→`NEGOTIATING` and `SYNC_DETECTED`→`HANDSHAKE_RESPOND` transitions), it is immutable for the remainder of the session's lifetime. No event causes a live session to silently change its `session_id`.
- **INV-S2 (single live role):** an endpoint is never simultaneously in an initiator-role and a responder-role state machine for the *same* peer and the *same* handshake attempt (glare resolution, §5, is specifically the mechanism that collapses two would-be-simultaneous attempts into exactly one role assignment per side, before any further state is created).
- **INV-S3 (idempotent retry):** retransmitting any control packet whose effect has already been applied (duplicate `SESSION_INIT`, `SESSION_ACK`, `CAPS`, `CAPS_ACK`, `FIN`) never creates new session state and never regresses to an earlier state — the receiving side's response to a duplicate is always either "re-send my last reply" or "no-op."
- **INV-S4 (bounded wait):** every non-terminal session-layer state has an associated timeout with a finite retry bound (§9), and every exhausted bound has a defined terminal state (`FAILED` or `CLOSED`). There is no session-layer state reachable via a valid packet sequence from which no timeout eventually fires.
- **INV-S5 (RST universality):** a validated, session-matching `RST` is honored identically (immediate transition to `FAILED`) from every non-terminal state, with no state-dependent exception — an implementation cannot be in a state where `RST` is ignored.
- **INV-S6 (CRC-failure transparency):** a header-CRC-failing packet has zero observable effect on protocol state, in every state, including `FAILED`/`CLOSED` — it is indistinguishable in its effect from channel noise that never arrived.

§10 of RFC-0004 formally builds on INV-S1–S6 (plus the transfer-layer invariants defined there) to argue deadlock/livelock freedom for the protocol as a whole.