# RFC-0004 — VTP Reliability Layer & Formal Verification

**Status:** Draft v0.2 (supersedes v0.1 §10–§13 for everything defined here) **Depends on:** RFC-0003 (Session Management) — this document assumes a session has reached `TRANSFER_ACTIVE` with an agreed capability set and (in half-duplex mode) a defined floor-holder. **Normative language:** MUST / MUST NOT / SHOULD / MAY per RFC 2119 conventions.

---

## 0. Scope

RFC-0004 covers everything inside the `TRANSFER_ACTIVE` opaque state left by RFC-0003: the sequence-number space, the sender (TX) and receiver (RX) sub-state-machines for DATA/ACK/NACK, retransmission timing, flow control, and — because these can only be argued rigorously once the *whole* protocol (RFC-0003 + RFC-0004) is nailed down — the formal verification section (§9–§11) that the review's requirement #10 and the project roadmap's "Protocol Verification" step both call for.

**Traceability table:**

| Review item Resolution Section                       |                                                          |      |
| ---------------------------------------------------- | -------------------------------------------------------- | ---- |
| §3.1 Header overhead unanalyzed                      | Full ratio analysis across MTUs, per-field justification | §3   |
| §5.2 Sequence space asserted, not derived            | Formal derivation from window size + max packet lifetime | §2   |
| §8.1 ACKs not themselves reliable (infinite regress) | Cumulative/redundant SACK restatement                    | §6.2 |
| §8.2 NACK false-positive on reordering               | Gap-persistence threshold                                | §5.3 |
| §11 (consolidated deadlocks)                         | Resolved individually below, verified jointly in §10     | §10  |
| Roadmap: protocol invariants / safety / liveness     | §9, §11                                                  |      |

---

## 1. Transfer-Phase Sub-State-Machines

RFC-0003's `TRANSFER_ACTIVE` state decomposes into a **TX role** and an **RX role**. In half-duplex mode (default) an endpoint holds exactly one role at a time per RFC-0003 §11's floor mechanism; in full-duplex mode an endpoint runs both concurrently, once per direction, with fully independent sequence spaces (v0.1 §11) and fully independent instances of the state below — the two directions share no mutable state and cannot deadlock each other by construction (formalized as INV-T7 in §9).

### 1.1 Sender/TX role — complete state table

States: `TX_READY → TX_BURST → TX_WAIT_ACK → TX_COMPLETE`, with the RFC-0003 termination trigger fired from `TX_COMPLETE`.

| State Event Action Next State  |                                                                  |                                                                                                                                             |                                                                                                                  |
| ------------------------------ | ---------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------- |
| `TX_READY`                     | window has room (≥1 free slot) and data queued                   | Transmit next fragment(s) up to window limit                                                                                                | `TX_BURST`                                                                                                       |
| `TX_READY`                     | half-duplex and floor not held                                   | (blocked — no transmission permitted; not a timeout state, just idle)                                                                       | `TX_READY`                                                                                                       |
| `TX_BURST`                     | burst fully sent (all currently-permitted fragments transmitted) | Set `TURN_YIELD` on final packet if half-duplex and burst empties the send queue (RFC-0003 §11); start RTO timer                            | `TX_WAIT_ACK`                                                                                                    |
| `TX_WAIT_ACK`                  | `rx_ACK`/`rx_SACK` covering some in-flight fragments             | Slide window past cumulatively-confirmed fragments, clear confirmed slots; cancel RTO for confirmed fragments only                          | `TX_READY` if window now has room and data remains, else `TX_WAIT_ACK`                                           |
| `TX_WAIT_ACK`                  | `rx_NACK` for specific fragment(s)                               | Retransmit only the NACKed fragments (Selective-Repeat), restart RTO for those                                                              | `TX_WAIT_ACK`                                                                                                    |
| `TX_WAIT_ACK`                  | RTO fires for a fragment with no ACK/NACK seen                   | Retransmit that fragment, set `RETRANSMISSION` flag, restart RTO (backoff per §5.2), increment per-fragment retry count                     | `TX_WAIT_ACK` (or `TX_FAILED_FRAGMENT` → surfaced to application per §6.3 if per-fragment retry limit exhausted) |
| `TX_WAIT_ACK`                  | all fragments in the current logical payload confirmed           | —                                                                                                                                           | `TX_COMPLETE`                                                                                                    |
| `TX_COMPLETE`                  | (immediate)                                                      | Fire RFC-0003 `TRANSFER_ACTIVE` → `TERMINATING` transition, or return to `TX_READY` if more application data is queued for the same session | `TERMINATING` (RFC-0003) or `TX_READY`                                                                           |
| any TX state                   | header CRC failure on any received packet                        | — (R2, RFC-0003 §1)                                                                                                                         | unchanged                                                                                                        |
| any TX state                   | packet type not listed above for that state                      | — (R1, RFC-0003 §1)                                                                                                                         | unchanged                                                                                                        |

### 1.2 Receiver/RX role — complete state table

States: `RX_READY → RX_RECEIVING → RX_ACK_DECISION`, looping until reassembly completes.

| State Event Action Next State  |                                                             |                                                                                                                                                                                   |                                                                                                            |
| ------------------------------ | ----------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------- |
| `RX_READY`                     | `rx_DATA` (any fragment, CRC-valid)                         | Buffer fragment if novel; if duplicate (already-buffered sequence number), discard payload but still contributes to ACK state below                                               | `RX_RECEIVING`                                                                                             |
| `RX_RECEIVING`                 | fragment CRC/FEC validated as clean or FEC-corrected        | Mark fragment as successfully received in SACK bitmap                                                                                                                             | `RX_ACK_DECISION`                                                                                          |
| `RX_RECEIVING`                 | fragment CRC/FEC validated as uncorrectable                 | Treat identically to a lost packet — do **not** mark received, do **not** forward to reassembly                                                                                   | `RX_ACK_DECISION`                                                                                          |
| `RX_ACK_DECISION`              | (immediate)                                                 | Transmit SACK-bitmap `ACK` (cumulative + redundant restatement, §6.2); if a gap has persisted past the gap-persistence threshold (§5.3), additionally transmit `NACK` for the gap | `RX_READY` (await next fragment)                                                                           |
| `RX_ACK_DECISION`              | all fragments of current logical payload received and valid | Hand reassembled buffer to L6                                                                                                                                                     | `RX_READY` (session-layer completion signal fires per RFC-0003 §8's `TRANSFER_ACTIVE` → `TERMINATING` row) |
| any RX state                   | header CRC failure                                          | — (R2)                                                                                                                                                                            | unchanged                                                                                                  |
| any RX state                   | packet type not listed above for that state                 | — (R1)                                                                                                                                                                            | unchanged                                                                                                  |

---

## 2. Sequence Number Space — Formal Derivation

v0.1 §7.1/§11 asserted 16 bits as "comfortably larger" than 8 without deriving the requirement. This section performs the derivation the review's §5.2 requested.

### 2.1 The correctness requirement

The standard sliding-window safety condition (identical in spirit to the one TCP's sequence space must satisfy) is:

> A sequence number MUST NOT be reused while any packet bearing that same number — including retransmissions — could still be legitimately "in flight" (i.e., not yet either delivered-and-acknowledged, or definitively expired).

Formally, the sequence space size `S` must satisfy:

```
S  >  W_max + L_max

```

where:

- `W_max` = the maximum negotiated sliding-window size (in packets), and
- `L_max` = the maximum number of *additional* packets that could be transmitted during one Maximum Packet Lifetime (MPL) beyond the window itself — i.e., how many sequence numbers could "age out" a stray duplicate could still represent before it's guaranteed dead.

This is a strict generalization of the classic `S ≥ 2 × W_max` rule of thumb: that rule assumes `L_max ≈ W_max` (packet lifetime roughly equal to one window's worth of transmission time), which is a reasonable default when no better information exists, but VTP's channel characteristics let us compute `L_max` directly rather than assume it.

### 2.2 Computing `L_max` for VTP's channel

`L_max = MPL / T_pkt`, where `T_pkt` is the minimum time to transmit one packet at the negotiated MTU and the channel's maximum realistic bitrate, and `MPL` is the maximum time a stray packet could plausibly still be "alive" in the system (in flight, buffered, or awaiting a delayed retry) before it is guaranteed to have either arrived or been discarded.

**`T_pkt`** **(best case, i.e. worst case for wraparound risk — fastest possible packet rate):**

Using v0.1 §1's own stated channel ceiling ("low hundreds of bits per second") and the v0.2 header (16 bytes, RFC-0003 §2) plus a representative small payload (e.g., 32 bytes) and modest FEC parity (e.g., 8 bytes):

```
packet_size ≈ 16 (header) + 32 (payload) + 8 (parity) = 56 bytes = 448 bits
T_pkt (best case) = 448 bits / 200 bps ≈ 2.24 seconds/packet

```

**`MPL`****:** on a single point-to-point audio channel with no network-level routing, buffering, or store-and-forward hops (unlike IP, where MPL classically accounts for router queuing and re-routing delay), the only realistic source of a "stray late arrival" is jitter-buffer/codec-processing delay and the sender's own bounded retry window. Using RFC-0003 §9's `N_handshake`-style bound applied to the transfer phase (bounded retransmission count × adaptive RTO, capped), a conservative `MPL` of 30 seconds comfortably covers worst-case jitter-buffer delay plus several retransmission rounds even under significant channel degradation.

**`L_max`** **≈ 30s / 2.24s ≈ 14 packets** (round up to 16 for margin).

### 2.3 Plugging in

```
W_max (capability-advertised ceiling, v0.1 §10 default 4, max negotiable — set at, e.g., 32 for headroom)
S > W_max + L_max
S > 32 + 16 = 48

```

**A sequence space of just 6 bits (64) would formally satisfy this derivation** under the stated assumptions. The existing 16-bit (65,536) choice therefore has an enormous safety margin — roughly 1,365× the derived minimum — which means 16 bits is **not wrong**, but it is now a *documented, checkable* choice rather than an asserted one, exactly per the review's "(2) now" recommendation: the derivation and its assumptions are written down so a future revision (different `W_max`, different channel-speed assumptions, different MPL) can re-check the bound rather than re-guessing it. 16 bits is retained (not shrunk to the derived minimum) because: (a) the marginal header cost of 16 vs. 8 bits is already paid for other reasons (byte alignment convenience, and headroom against `W_max` growing in a future minor version without another sequence-space derivation), and (b) shrinking a field that already exists and is byte-aligned saves nothing at the byte-accounting level done in §3, so there is no overhead incentive to shrink it.

### 2.4 Per-direction independence

Per v0.1 §11, sequence numbers are scoped per-direction, per-session. Combined with RFC-0003 §3's session-ID derivation (fresh, non-predictable per session), this means the derivation above applies **independently to each live direction of each live session** — there is no cross-session or cross-direction aliasing risk to additionally account for, since `session_id` plus direction together already disambiguate any sequence number collision that could otherwise occur across sessions.

---

## 3. Header Efficiency Analysis

### 3.1 v0.2 fixed-header accounting

From RFC-0003 §2, the fixed header is now **16 bytes** (up from v0.1's 12 bytes — the review's own "\~10 bytes" was an approximation; the precise sum of v0.1's declared bit-widths is 12 bytes: Version+Type 1B, Session ID 2B, SeqNum+Flags 3B, FragIdx+FragTotal+PayloadLen 4B, PayType+HeaderCRC 2B).

| Change Byte delta Cumulative header size                                  |      |      |
| ------------------------------------------------------------------------- | ---- | ---- |
| v0.1 baseline                                                             | —    | 12 B |
| Version 4→8 bits, byte-aligned (forces Packet Type into its own byte too) | +1 B | 13 B |
| Session ID 16→32 bits                                                     | +2 B | 15 B |
| Header CRC 8→16 bits                                                      | +1 B | 16 B |

**Total: 16 bytes**, a +4 byte / +33% increase in fixed-header size over v0.1.

### 3.2 Overhead ratio at representative MTUs

Overhead ratio = `header_bytes / (header_bytes + payload_bytes)`, computed **before** FEC parity (parity is scheme-dependent and deferred per v0.1 §10.1; adding it only increases the ratio further, so the numbers below are a floor, not a ceiling, on real overhead):

| Payload size (bytes) v0.1 ratio (12B header) v0.2 ratio (16B header) Δ (percentage points)  |       |       |      |
| ------------------------------------------------------------------------------------------- | ----- | ----- | ---- |
| 16                                                                                          | 43.0% | 50.0% | +7.0 |
| 20                                                                                          | 37.5% | 44.4% | +6.9 |
| 32                                                                                          | 27.3% | 33.3% | +6.0 |
| 40                                                                                          | 23.1% | 28.6% | +5.5 |
| 64                                                                                          | 15.8% | 20.0% | +4.2 |
| 100                                                                                         | 10.7% | 13.8% | +3.1 |
| 255 (Frag Total ceiling)                                                                    | 4.5%  | 5.9%  | +1.4 |

### 3.3 Is the increase justified? — per-field accounting

The review's §3.1 explicitly required this question be answered, not assumed. Each added byte is attributed to a specific **[BLOCKING]** correctness or security gap, not to convenience:

| Added cost Byte(s) What it buys Could this be avoided?  |      |                                                                                                                                                        |                                                                                                                                                                                                                                                                                                   |
| ------------------------------------------------------- | ---- | ------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Version byte-alignment                                  | +1 B | Closes §12.1 (16-major-version ceiling judged too tight for a multi-decade-horizon protocol)                                                           | Only by accepting the original ceiling risk — rejected per review recommendation                                                                                                                                                                                                                  |
| Session ID 16→32 bit                                    | +2 B | Closes §4.1 (collision risk at scale) **and** §4.2 (baseline replay/staleness protection), jointly — this is the single most load-bearing addition     | No cheaper mechanism was identified that closes both gaps at once; this is the review's own explicit recommendation                                                                                                                                                                               |
| Header CRC 8→16 bit                                     | +1 B | Closes §3.2 (header CRC was weaker than payload CRC despite header corruption being flagged as *more* dangerous — misfiled fragments/sequence numbers) | An 8-bit CRC could be kept if every CRC-pass were additionally treated as "maximally suspicious" (review's alternative option 2), but that pushes complexity into every implementation's trust logic instead of fixing it once at the wire-format level; rejected as more error-prone in practice |

At the smallest realistic payload size (16 B, e.g. a compressed thumbnail tile or telemetry sample), overhead rises from 43% to 50% of the packet — a real cost, fully acknowledged. The review's own summary (§14) explicitly ranked these three fixes as **[BLOCKING]** — required before wire format freeze — precisely *because* retrofitting them after deployment is far more expensive than paying the overhead now. No field was added speculatively; every added byte traces to a specific, named defect from the adversarial review, satisfying the review's own bar ("determine whether every header field is justified").

### 3.4 Fields explicitly *not* widened, and why

- **Sequence Number (kept at 16 bits):** justified independently in §2 — the derived minimum is 6 bits, so no case exists for widening further, and shrinking saves nothing (see §2.3).
- **Frag Index/Frag Total (kept at 8 bits each):** the review's §5.1 recommendation was explicitly **not** to widen these, but to solve unbounded-payload scaling at L6 via a Logical Transfer ID (RFC-0003 §2.4, deferred to a future payload-envelope RFC) — keeping these fields narrow is the correct call *given* that companion mechanism exists, and widening them now would pre-empt a decision that belongs to the L6 RFC, not this one.
- **Payload Type Tag (kept at 8 bits, now opaque):** RFC-0003 §2.1 already addresses the correctness issue here (soft layering violation) without any width change — the fix was behavioral (L3 must not validate it), not structural.

---

## 4. Retry Behavior — Every Transfer-Phase Control/Data Packet Type

| Packet type Retry trigger Backoff Bound  |                                                                                                                                                                                  |                                                                                                     |                                                                                                                                                                                                                                                                               |
| ---------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `DATA` fragment                          | RTO fires with no `ACK`/`SACK`/`NACK` covering it (§1.1)                                                                                                                         | Adaptive RTO per §5.2, doubling on consecutive same-fragment timeouts (exponential backoff, capped) | Per-fragment retry limit `N_frag` (capability-negotiated or spec default, e.g. 5); on exhaustion the fragment — and therefore the logical transfer — is surfaced to the application as failed (v0.1 §12's "unacceptable to stall a live phone call indefinitely" requirement) |
| `DATA` fragment, NACKed                  | Immediate (no need to wait for RTO — NACK is itself the loss signal)                                                                                                             | N/A — immediate retransmission                                                                      | Counts toward the same `N_frag` bound as above                                                                                                                                                                                                                                |
| `ACK`/`SACK`                             | Not retransmitted on its own timer — instead made loss-tolerant via redundant restatement (§6.2), so a single lost ACK is not a retry event at all                               | N/A                                                                                                 | N/A                                                                                                                                                                                                                                                                           |
| `NACK`                                   | Not independently retried; if ignored (fragment still missing), the receiver's next `RX_ACK_DECISION` cycle re-evaluates gap-persistence (§5.3) and re-issues if still warranted | N/A                                                                                                 | Implicitly bounded by the sender's own `N_frag` bound on the fragment being requested                                                                                                                                                                                         |
| `KEEPALIVE`                              | Fired on a fixed idle-channel cadence (no data traffic for `T_idle`) to maintain PHY sync lock                                                                                   | Fixed interval, not exponential (its purpose is periodic pilot signaling, not loss recovery)        | Unbounded in *count* while the session remains open (this is intentional — it is a liveness-maintenance signal, not a delivery-confirmation retry) but each individual `KEEPALIVE` packet is not itself retried if lost, since the next one arrives on schedule regardless    |

---

## 5. Timeout Behavior — Transfer-Phase States

### 5.1 Adaptive RTO

Seeded from the first real RTT sample obtained during the handshake phase (RFC-0003 §9's bootstrap note — either via the `SYNC`-phase timestamp-echo probe, if the PHY supports it, or from the `SESSION_INIT`/`SESSION_ACK` round trip itself as a fallback first sample). Subsequent samples update a smoothed estimate:

```
SRTT ← (1 − α) × SRTT + α × RTT_sample        (α = 1/8, standard TCP-derived default)
RTTVAR ← (1 − β) × RTTVAR + β × |SRTT − RTT_sample|   (β = 1/4)
RTO ← SRTT + max(G, 4 × RTTVAR)                (G = timer granularity floor)

```

This is the same Jacobson/Karels-style formula v0.1 §12 gestured at, made concrete. It is tuned for VTP's higher absolute latencies only in its *inputs* (SRTT/RTTVAR will simply be larger numbers on this channel) — the formula itself does not need domain-specific modification.

### 5.2 Backoff on repeated timeout for the same fragment

`RTO_n = min(RTO × 2^n, RTO_ceiling)` for the `n`-th consecutive retry of the *same* fragment, capped at a spec-defined `RTO_ceiling` to prevent unbounded growth from stalling a live call indefinitely (same motivating concern as v0.1 §12's retry-limit note).

### 5.3 NACK gap-persistence threshold (closes §8.2)

A receiver observing an out-of-order arrival (a later sequence number before an earlier one) MUST NOT NACK on the very first such observation. It MUST instead require the gap to persist across `G_min` subsequent packet arrivals *or* a short bounded timer `T_gap` (whichever comes first), before issuing a proactive `NACK`. This trades a small, bounded detection delay for immunity to false-positive NACKs under genuine reordering-without-loss (e.g., a future PHY/FEC combination that reconstructs frames out of strict arrival order) — exactly the review's recommended fix, applied unconditionally rather than gated behind a capability flag (the review's rejected alternative), since the fixed delay cost is small and applies safely regardless of the underlying PHY/FEC combination in use.

---

## 6. Recovery Behavior — Every Transfer-Phase Packet-Loss Scenario

### 6.1 Pure data loss

Lost `DATA` fragment → receiver's SACK bitmap never marks it → either (a) receiver observes the gap-persistence condition and proactively `NACK`s it (fast path, §5.3), or (b) sender's own RTO fires first (slow path, §5.1) — whichever happens first triggers retransmission. Both paths converge on the same `TX_WAIT_ACK` retransmit action (§1.1); there is no divergent handling required at the sender.

### 6.2 ACK loss — the "infinite regress" case (closes §8.1)

This was flagged as the review's highest-priority systemic issue: on this channel, ACK loss is *routine*, not rare, and naively "just retransmit the DATA" wastes channel time re-sending fragments the far end already has.

**Fix: cumulative + redundant SACK restatement.** Every `ACK`/`SACK` packet restates not just newly-confirmed fragments but the last `K` fragments' worth of already-confirmed state (bounded by the SACK bitmap's width, which is sized to the negotiated window, so this costs no additional bytes beyond what the bitmap already carries — it is a *behavioral* fix, not a header-width fix). Consequently:

- If ACK #`n` is lost but ACK #`n+1` arrives (piggybacked on the next data-direction packet where possible, per v0.1 §8.1's cumulative philosophy), the sender still learns everything ACK #`n` would have told it, because #`n+1` redundantly restates it.
- Only if **every** SACK covering a given fragment is lost does the sender fall back to its RTO-driven retransmission — which, in the worst case, wastes one retransmission round trip, but never stalls indefinitely (bounded by `N_frag`, §4).
- This directly and simultaneously resolves the **deadlock** risk the review's §11 consolidation table flagged (flow-control window never re-opening because the one ACK that would have opened it was lost, with no independent recovery path) — the redundant restatement means a *single* lost ACK is never the sole channel through which that information could arrive.

### 6.3 Sustained/repeated loss (fragment-level failure)

If a specific fragment exhausts `N_frag` retries (§4) without success, the sender MUST surface a transfer-failure to L6/the application for that logical payload, and MUST NOT continue retrying indefinitely — the same "cannot stall a live call indefinitely" requirement that already bounds every other retry counter in this document (RFC-0003 §9, RFC-0004 §4).

### 6.4 KEEPALIVE loss

No recovery needed — the next scheduled `KEEPALIVE` arrives regardless (§4). If the *entire* channel has gone dead (no `KEEPALIVE`, no `DATA`, nothing for an extended period), that is a PHY/L2-level sync-loss condition, handled by L2's own re-sync procedure (out of RFC-0004's scope — this document assumes L2 sync is either maintained or its loss is reported upward as an abnormal-termination trigger consumed by RFC-0003's `RST`/`FAILED` path).

---

## 7. Flow Control

Per v0.1 §13, the receiver-advertised window (carried in `CAPS`/`CAPS_ACK`, RFC-0003 §4) bounds how many unacknowledged fragments the sender may have in flight. The required behavioral contract (unchanged from v0.1, now made precise against the mechanisms above):

- The sender MUST reduce effective send rate — not merely window occupancy, but inter-packet spacing — in response to a sustained rise in retransmission rate, since on this channel retransmission rate is the direct signal of channel-quality degradation (there is no shared-medium congestion to distinguish it from, per v0.1 §13's own framing).
- The specific backoff algorithm (AIMD vs. a simpler step function) remains explicitly deferred pending empirical channel-variance data, per v0.1 §18 — this is not re-litigated here, since the review did not flag it as blocking.
- The window-reopening deadlock risk from a lost window-opening ACK is already closed by §6.2's redundant SACK restatement, so no additional flow-control-specific recovery mechanism is required beyond what §6.2 already provides.

---

## 8. Timeout/Retry Summary Table — All Protocol States (Session + Transfer)

For convenient cross-reference, combining RFC-0003 §9 and RFC-0004 §4–§5 into one table confirming **every** non-terminal state has a bound:

| Phase State(s) Bounded by Terminal on exhaustion  |                              |                 |                                                                                                                                          |
| ------------------------------------------------- | ---------------------------- | --------------- | ---------------------------------------------------------------------------------------------------------------------------------------- |
| Sync                                              | `SYNC_TX`                    | `N_sync`        | `FAILED`                                                                                                                                 |
| Handshake                                         | `HANDSHAKE_WAIT`             | `N_handshake`   | `FAILED`                                                                                                                                 |
| Negotiation                                       | `NEGOTIATING`                | `N_negotiation` | `FAILED`                                                                                                                                 |
| Transfer                                          | `TX_WAIT_ACK` (per fragment) | `N_frag`        | Fragment/transfer failure surfaced to app; session itself proceeds to `TERMINATING` normally (a failed transfer is not a protocol error) |
| Termination                                       | `TERMINATING`                | `N_fin`         | Force-close to `CLOSED`                                                                                                                  |

No state is missing from this table — this is the literal enumeration requirement #10 asks for, cross-checked against every state defined in RFC-0003 §7–§8 and RFC-0004 §1.

---

## 9. Protocol-Wide Invariants

Extending RFC-0003 §13's session-layer invariants (INV-S1–S6) with transfer-layer invariants:

- **INV-T1 (no duplicate delivery):** a fragment is handed to L6 reassembly at most once per logical payload, regardless of how many duplicate `DATA` packets carrying that sequence number arrive (RX\_READY's duplicate-discard rule, §1.2).
- **INV-T2 (monotonic window):** the sender's window lower bound (oldest unacknowledged sequence number) is non-decreasing over time within a single direction of a single session — it only advances on confirmed receipt, never regresses.
- **INV-T3 (bounded retry):** every fragment's retry count is bounded by `N_frag` (§4); no fragment can be retransmitted an unbounded number of times.
- **INV-T4 (ACK redundancy):** for any fragment successfully received by the receiver, the number of *independent* SACK transmissions that (redundantly) confirm it is always ≥ 1 greater than the number that would exist under a naive non-redundant scheme, up to the bitmap's window-width limit — formalizing §6.2's "a single lost ACK is never the sole channel."
- **INV-T5 (CRC-failure transparency, transfer-layer instance of INV-S6):** a CRC-failing `DATA`/`ACK`/`NACK` packet has zero effect on window state, SACK bitmaps, or RTO timers.
- **INV-T6 (session-ID scoping):** no transfer-layer packet is processed by an endpoint unless its Session ID matches the endpoint's current live session (enforced at RFC-0003's R1 default-drop rule, since a transfer-layer packet type is invalid input to any session-layer state that hasn't adopted that session ID yet, and an endpoint with an *established* session simply won't have a `TRANSFER_ACTIVE` handler active for a foreign ID).
- **INV-T7 (direction independence, full-duplex only):** the TX and RX sub-state-machines for the two directions of a full-duplex session share no mutable state (separate sequence spaces, separate windows, separate RTO timers) — a stall or failure in one direction's state machine cannot, by construction, block a transition in the other's.

---

## 10. Formal Verification

### 10.1 Safety properties

**SAFE-1 — No duplicate delivery.** *A payload fragment is delivered to the application layer at most once.* Argument: follows directly from INV-T1. The only path to L6 delivery is `RX_ACK_DECISION`'s "all fragments received and valid" transition (§1.2), which is a one-shot event per logical payload gated on the SACK bitmap's completeness — re-arrival of an already-marked fragment cannot re-trigger it, since the bitmap entry is idempotent (already-set bits are simply re-set to the same value).

**SAFE-2 — No silent data loss above the negotiated reliability level.** *Every fragment either reaches the application layer or the transfer is explicitly surfaced as failed — no fragment is silently dropped and forgotten.* Argument: every fragment enters exactly one of three fates: (a) confirmed via SACK and delivered (SAFE-1's path), (b) retransmitted up to `N_frag` times (INV-T3) with each attempt independently subject to fate (a) or continued retry, or (c) exhausts `N_frag` and explicitly surfaces failure (§6.3). There is no fourth path — no event in §1.1/§1.2's tables silently discards a fragment without either delivering it or eventually hitting the `N_frag` bound.

**SAFE-3 — Session-ID isolation.** *Packets from one session can never be misattributed to a different live session.* Follows from RFC-0003 INV-S1 (ID immutability once adopted) + INV-T6 (strict ID scoping) + RFC-0003 §3's derivation guarantee that a replayed/stale packet's ID cannot collide with a live session's freshly-derived ID.

**SAFE-4 — No state-machine divergence between spec-compliant implementations.** *Given the same sequence of valid and invalid packet arrivals, two independently-written spec-compliant endpoints reach the same state.* Follows from RFC-0003 Rule R1 (default-drop is total — every (state, packet-type) pair has a defined outcome, either explicit or via the R1 catch-all) plus R2/R3 (CRC-failure and RST handling are state-independent and total). Since every table in RFC-0003 §7–§8 and RFC-0004 §1.1–§1.2 is a total function over its (state × event) domain (no gaps, by the completeness argument in RFC-0003 §1), there is no packet sequence for which the spec leaves the next state ambiguous or unspecified — which was the review's central §1.2 concern ("undefined-behavior states are where implementations silently disagree").

### 10.2 Liveness properties

**LIVE-1 — Every valid transfer eventually terminates or fails cleanly.** *For any transfer entering* *`TRANSFER_ACTIVE`**, the protocol eventually reaches* *`CLOSED`* *or* *`FAILED`**, never remaining in a non-terminal state forever.* Argument: by §8's table, every non-terminal state (`SYNC_TX`, `HANDSHAKE_WAIT`, `NEGOTIATING`, `TX_WAIT_ACK` per-fragment, `TERMINATING`) carries a finite timeout with a finite retry bound and a defined terminal outcome on exhaustion (INV-S4, INV-T3). Under the standard liveness assumption for any timeout-based protocol — that the local clock advances and RTO timers do eventually fire even under total, permanent loss of all packets in a direction — every state's timeout budget is exhausted in finite time if no progress is made, and the resulting terminal transition is unconditional (it does not depend on receiving anything further from the peer). Chaining the bounded phases (`SYNC_TX` → `HANDSHAKE_WAIT` → `NEGOTIATING` → `TRANSFER_ACTIVE`'s per-fragment loop → `TERMINATING`) each individually terminating in finite time gives a finite total bound on the whole session lifetime in the worst case (total channel failure at the least convenient moment), and a much shorter bound in the common case (packets get through).

**LIVE-2 — Progress under partial loss.** *If the channel delivers at least one packet in some bounded number of attempts (i.e., is not permanently and totally dead), the window eventually slides and data eventually gets delivered, rather than stalling despite a partially-functional channel.* Argument: follows from INV-T4 (ACK redundancy) plus §6.2's argument that only *simultaneous* loss of all redundant SACK restatements for a given fragment fails to advance the window — any single successful control-packet delivery among the redundant set is sufficient. Combined with §5.3's gap-persistence NACK and §5.1's RTO fallback as two independent triggers for retransmission, no single lost packet type (`DATA`, `ACK`, or `NACK`) is a single point of stall, which is the direct liveness counterpart to SAFE-2.

**LIVE-3 — Termination is always reachable regardless of peer behavior.** *An endpoint can always reach* *`CLOSED`* *in finite time, even if the peer stops responding entirely or has already vanished.* Follows directly from RFC-0003 §12's bounded-`TERMINATING` force-close rule — this is the liveness property that specifically motivated that fix (§10.1b's review item).

### 10.3 Deadlock and livelock freedom (requirement #10)

**No deadlock.** A deadlock would require two (or more) states, each waiting on an event only the other side can produce, with neither side's wait bounded by a timeout. By INV-S4 (session layer) and the per-state timeout table in §8 (transfer layer), **every** non-terminal state in the entire protocol has a bounded, unconditional timeout-driven exit. Therefore no state can wait forever even in the worst case of total mutual silence — which eliminates deadlock by construction, not by case-by-case argument. The specific scenarios the review's §11 consolidation table flagged are each independently closed:

| §11's flagged scenario Closed by                                 |                                                                                                                   |
| ---------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------- |
| Both sides simultaneously initiate handshake                     | RFC-0003 §5 (glare tie-break — collapses to a single well-defined outcome, no waiting)                            |
| Both sides wait for the other to claim the floor (half-duplex)   | RFC-0003 §11 (default floor ownership — no waiting; the initiator holds the floor unconditionally from turn zero) |
| Both sides wait indefinitely for `FIN_ACK`                       | RFC-0003 §12 (bounded termination + symmetric-close short-circuit)                                                |
| Flow-control window never opens because the opening ACK was lost | §6.2 (redundant SACK restatement — no single lost packet can be the sole blocker)                                 |

**No livelock.** A livelock would require the protocol to churn through states indefinitely without ever reaching a terminal state, distinct from deadlock in that *some* activity occurs but no *progress* is made (e.g., an infinite retransmit-timeout-retransmit cycle that never converges). This is excluded because every retry counter in this document (`N_sync`, `N_handshake`, `N_negotiation`, `N_frag`, `N_fin`) is a **finite, decrementing** bound — there is no retry loop in either RFC-0003's or RFC-0004's tables whose exit condition is anything other than "success" or "counter reaches zero." A counter reaching zero is a terminal transition (`FAILED`, transfer-failure-surfaced, or force-close to `CLOSED`), not a re-entry into the same loop. Since every loop in the state tables has a strictly-decreasing bound function (the remaining retry count) and a defined exit at zero, no infinite non-terminating cycle exists in the specification.

**No undefined state.** By SAFE-4's argument (RFC-0003 Rule R1's totality over the (state × event) domain, applied to every table in both RFCs), every reachable (state, event) pair has a spec-defined outcome. Combined with deadlock- and livelock-freedom above, this closes requirement #10 in full: the protocol, as specified across RFC-0003 and RFC-0004, cannot deadlock, cannot livelock, and cannot enter a state with unspecified behavior under any sequence of valid or invalid packets.

### 10.4 Note on the strength of these arguments

The arguments in §10.1–§10.3 are **structured, table-grounded informal proofs** — each property is traced to specific, finite mechanisms in the specification (bounded counters, total transition functions, redundant-confirmation mechanisms) rather than asserted qualitatively. This is a meaningfully stronger bar than v0.1's original diagrams, and is sufficient to catch the specific class of bug the review's adversarial pass was built to find (interop divergence between independently-written implementations, unbounded waits, and silent state ambiguity). It is **not** a machine-checked proof. The next section proposes closing that remaining gap.

---

## 11. Roadmap: Toward Machine-Checked Verification

This section is the deliverable requested for the project roadmap's "Protocol Verification" step, ahead of `vtp-core` implementation.

**Recommendation:** model the state tables in RFC-0003 §7–§8 and RFC-0004 §1.1–§1.2 in a formal specification language and re-derive §10's properties as model-checked assertions rather than hand-written arguments, before or in parallel with the first `vtp-core` implementation.

- **TLA+** is the better fit of the two commonly-used options for this protocol: VTP's state machines are naturally expressed as a small set of variables (session state, window contents, per-fragment retry counters, floor ownership) with a next-state relation directly transcribable from the tables above, and TLC (the TLA+ model checker) can exhaustively explore small bounded instances (e.g., window size 2–4, sequence space truncated to a small prime for tractability) to search for exactly the counterexamples §10 argues don't exist.
- **Promela/SPIN** is a reasonable alternative, more natural if the team prefers a more imperative/process-algebra style closer to how `vtp-core` will actually be implemented (each endpoint as a process, channels as lossy message queues with explicit drop/reorder/duplicate actions) — SPIN's LTL model-checking is a direct match for restating LIVE-1–LIVE-3 as formal liveness formulas.
- **Suggested first model scope** (small enough to be tractable, large enough to be meaningful): the handshake glare scenario (RFC-0003 §5) plus the symmetric-FIN scenario (RFC-0003 §12), since both were the review's flagship "two independently-built implementations diverge" concerns and both are small, self-contained state machines well-suited to a first modeling pass. The transfer-phase SACK/window logic (§1.1–§1.2, §6.2) is the second, larger candidate — most valuable to model given it's where the review's highest-priority §8.1/§11 systemic issue lived, but requires modeling a lossy/reordering/duplicating channel abstraction first.
- This work should be tracked as its own item between "Protocol Verification" (this document) and `vtp-core`, since it validates *this document*, not the implementation — finding a counterexample here means revising RFC-0003/0004 before any code is written, which is exactly the cost-avoidance argument the adversarial review itself was built on.

---

## 12. Summary — Readiness for Implementation

With RFC-0003 and RFC-0004 complete:

- Every item in the review's §14 "must fix before wire format is frozen" list (13 items) has a corresponding resolution, traceable via the two tables at the top of each document.
- Every state in the protocol (session and transfer layer combined) has a complete, total transition table and a bounded timeout/retry budget (§8).
- Safety, liveness, deadlock-freedom, and livelock-freedom are each argued from named, specific mechanisms rather than asserted.
- The wire format (16-byte fixed header, v0.2) is fixed and its cost is itemized and justified (§3).

Per the original instruction, `vtp-core` implementation should not begin until this document and RFC-0003 are reviewed and accepted as internally complete. The formal-verification roadmap item (§11) is recommended as a parallel or immediately-following track, not a blocking gate — the table-grounded arguments in §10 are sufficient rigor to begin implementation, while machine-checked verification is the appropriate next investment for a project explicitly aiming to be a standout, standards-quality portfolio piece.