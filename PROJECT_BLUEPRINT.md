# VoicePix — Project Blueprint (v1.0)

> **This is the single source of truth for the VoicePix project.**
> Every contributor — human or AI — reads this document before making any engineering decision. This document replaces conversation history. If anything in chat history conflicts with this document, this document wins; update it first, then continue.

**Read order for anyone new to this project:** this file → `docs/RFC/` (in order) → `docs/DECISIONS.md` → current code. Part 14 below expands this into a full onboarding procedure.

---

## Part 1 — Vision

### 1.1 Project overview

VoicePix (protocol name: **VTP**, VoicePix Transport Protocol) transmits arbitrary binary data — images, files, telemetry, text — through the audio path of a standard cellular voice call, without relying on internet connectivity. It treats the voice channel the way TCP/IP treats an unreliable packet network: narrowband, lossy, codec-mediated, and hostile by default.

### 1.2 Objectives

- Define a layered, physical-layer-agnostic transport protocol (VTP) with a formally specified, interop-safe state machine.
- Build a reusable, platform-independent core library (`vtp-core`) implementing L2–L6.
- Validate the protocol against a simulated lossy channel before committing to real-world audio hardware.
- Ship a working Android reference client capable of sending a small image over a live voice call.

### 1.3 Long-term vision

VTP as a genuinely reusable, documented standard — not a single app's private wire format — usable by any future client (Android, embedded, desktop) that needs to move data over a voice-only channel: disaster/offline communication, low-connectivity regions, accessibility tooling, or any scenario where a phone call is the only channel available.

### 1.4 Scope

In scope: session management, capability negotiation, reliability/ARQ, flow control, fragmentation/reassembly, a pluggable FEC interface, a pluggable PHY interface, an Android reference implementation, and a simulated-channel test harness.

### 1.5 Non-goals

- VTP does **not** attempt to auto-detect data-vs-speech mid-call (explicit user action starts a transfer — VTP-spec-v0.1 §5.1).
- VTP does **not** mandate a specific modulation scheme, FEC algorithm, or CRC width — these are experimentally-driven and explicitly deferred (VTP-spec-v0.1 §18).
- VTP does **not** provide mandatory encryption in v0.1/v0.2 scope — confidentiality is capability-negotiated and optional (VTP-spec-v0.1 §16); a dedicated security review is a separate future phase, not bundled into core protocol work.
- VTP is **not** designed for multi-party/conference channels, only point-to-point calls.
- VTP is **not** attempting to compete with internet-based transfer when internet connectivity is actually available — it exists specifically for the no-connectivity case.

### 1.6 Research questions

See **Part 11 — Research Roadmap** for the full list and validation plan. Headline unknowns: realistic channel throughput/BER/PER on real carrier codecs; which modulation scheme (AFSK/PSK/chirp) performs best under that channel; whether full-duplex is AEC-safe; real-world backoff-algorithm tuning.

### 1.7 Success criteria

| Criterion | Measure |
|---|---|
| Protocol correctness | RFC-0003/0004 formal properties (SAFE-1–4, LIVE-1–3, deadlock/livelock-freedom) hold under `vtp-simulator` fuzzing |
| Interop | Two independently-instantiated `vtp-core` sessions (simulated adversarial loss/reorder/duplicate) never diverge in state |
| End-to-end viability | A ≤20 KB compressed image transfers successfully over a real cellular voice call in ≥1 documented test |
| Portfolio quality | The full RFC + verification trail is independently readable by someone who wasn't in the original design conversation |

---

## Part 2 — Architecture

### 2.1 Layer diagram

```
┌───────────────────────────────────────────┐
│  L6  Application / Payload Layer           │  vtp-core/payload/
├───────────────────────────────────────────┤
│  L5  Session & Negotiation Layer           │  vtp-core/session/     — RFC-0003
├───────────────────────────────────────────┤
│  L4  Reliability Layer                     │  vtp-core/reliability/ — RFC-0004
├───────────────────────────────────────────┤
│  L3  Packet / Framing Layer                │  vtp-core/framing/    — RFC-0003 §2
├───────────────────────────────────────────┤
│  L2  Synchronization & FEC Layer           │  vtp-core/fec/, sync/
├───────────────────────────────────────────┤
│  L1  Physical (Modulation) Layer            │  vtp-phy/ (pluggable, out-of-tree from core)
└───────────────────────────────────────────┘
```

Layer boundaries and the PHY abstraction contract are normative per VTP-spec-v0.1 §3–§4 and are **not** to be re-litigated per-module — any change to a layer boundary is a protocol-level (RFC) change, not a code-level refactor.

### 2.2 Component diagram

```
                     ┌─────────────────────┐
                     │   Android App /      │
                     │   Reference Client    │   (android/)
                     └──────────┬────────────┘
                                │ consumes
                     ┌──────────▼────────────┐
                     │      vtp-core          │   platform-agnostic protocol library
                     │  (L2–L6, pure logic,   │   (RFC-0003 + RFC-0004 implementation)
                     │   no I/O, no PHY)       │
                     └──────────┬────────────┘
                                │ implements PHY.* interface (VTP-spec-v0.1 §4)
                 ┌──────────────┴───────────────┐
                 ▼                               ▼
      ┌─────────────────────┐        ┌─────────────────────┐
      │   vtp-simulator       │        │      vtp-phy          │
      │ virtual lossy channel │        │  real audio modem      │
      │ (loss/reorder/dup/    │        │  (AFSK/PSK/chirp       │
      │  BER injection)        │        │   experiments)          │
      └─────────────────────┘        └─────────────────────┘
```

`vtp-core` MUST NOT import from `android/`, `vtp-phy/`, or `vtp-simulator/` — dependency direction is strictly one-way (apps/PHYs depend on core; core depends on nothing project-specific). This is the architectural guarantee that makes §2.1's PHY-swap promise real rather than aspirational.

### 2.3 Data flow (single fragment, happy path)

```
L6 payload bytes
  → L6 fragments into PayloadEnvelope chunks (VTP-spec-v0.1 §14)
  → L4 assigns sequence number, manages window (RFC-0004 §1.1 TX_BURST)
  → L3 frames into a v0.2 packet (RFC-0003 §2 header + payload)
  → L2 computes FEC parity, hands frame to PHY
  → L1 modulates to audio, transmits
    ...channel...
  → L1 demodulates audio to bitstream
  → L2 FEC-decodes, validates/corrects, hands frame to L3
  → L3 validates header CRC (RFC-0003 R2), parses fields
  → L4 updates SACK bitmap, decides ACK/NACK (RFC-0004 §1.2 RX_ACK_DECISION)
  → L6 reassembles once all fragments confirmed, delivers to application
```

### 2.4 Repository structure

See **Part 6** for the full annotated layout. Summary: `docs/` (this blueprint + RFCs + logs), `specs/` (frozen wire-format artifacts, generated from RFCs), `vtp-core/` (the protocol library), `vtp-simulator/`, `vtp-phy/`, `android/`, `experiments/` (throwaway research code, never a dependency of anything else).

### 2.5 Module responsibilities (vtp-core)

| Module | Responsibility | Governing RFC |
|---|---|---|
| `session/` | RFC-0003 §7–§8 state machines, handshake, glare, negotiation, termination | RFC-0003 |
| `reliability/` | RFC-0004 §1 TX/RX sub-state-machines, RTO, SACK/NACK, window | RFC-0004 |
| `framing/` | v0.2 header pack/unpack, CRC (RFC-0003 §2, §R2) | RFC-0003 |
| `fec/` | Pluggable FEC scheme interface + implementations (Reed–Solomon, convolutional — TBD, VTP-spec-v0.1 §10.1) | VTP-spec-v0.1 §10.1 |
| `sync/` | Frame boundary detection contract (post-demodulation) | VTP-spec-v0.1 §3 |
| `payload/` | `PayloadEnvelope`, type-tag registry, compression hooks | VTP-spec-v0.1 §14 (future RFC-0005) |
| `phy_iface/` | The `PHY.*` abstract interface only (no implementation) | VTP-spec-v0.1 §4 |

### 2.6 Dependency graph

```
android/         → vtp-core, vtp-phy
vtp-phy/         → vtp-core (phy_iface only)
vtp-simulator/   → vtp-core (phy_iface only)
vtp-core/        → (no project-internal dependencies)
experiments/     → anything, freely — never depended upon by others
```

Any PR introducing a dependency edge not shown above is a red flag and must be justified against §2.1/§2.2 before merge.

---

## Part 3 — RFC Index

| RFC | Title | Purpose | Current version | Depends on | Status | Anticipated future revisions |
|---|---|---|---|---|---|---|
| PRD | Product Requirements Document | Why VoicePix exists, user-facing goals | v1.0 | — | ✅ Complete | Revisit after Phase 6 real-call testing |
| VTP-spec | VoicePix Transport Protocol Specification | Layered architecture, PHY boundary, packet types, high-level session lifecycle | v0.1 | PRD | ✅ Complete, superseded field-by-field by RFC-0003/0004 | Fold accepted RFC-0003/0004 changes into a consolidated v0.2 spec once both are implementation-validated |
| DESIGN-REVIEW | Adversarial Protocol Review | Finds load-bearing gaps in VTP-spec v0.1 before wire-format freeze | v0.1 | VTP-spec v0.1 | ✅ Complete | None planned — historical record; re-run a fresh adversarial pass after RFC-0003/0004 implementation if scope grows significantly |
| RFC-0003 | Session Management | Complete session-layer (L5) state machines, header v0.2, handshake glare, capability negotiation, termination | v0.2 | VTP-spec v0.1, DESIGN-REVIEW | ✅ Complete, pending implementation validation | Split out RFC-0005 (Payload Envelope) to resolve the deferred §2.4 item (multi-transfer chaining) |
| RFC-0004 | Reliability & Formal Verification | L4 reliability sub-state-machines, sequence space derivation, header efficiency math, formal safety/liveness/deadlock arguments | v0.2 | RFC-0003 | ✅ Complete, pending implementation validation | Incorporate TLA+/Promela model-checking results (§11) as an addendum once modeled |
| RFC-0005 | Payload Envelope *(planned, not started)* | Logical Transfer ID / Part Index chaining for payloads exceeding the 255-fragment ceiling (DESIGN-REVIEW §5.1) | — | RFC-0003, RFC-0004 | 🔲 Not started | Required before any application needs to send payloads >255 fragments |
| RFC-0006 | Security Profile *(planned, not started)* | HMAC integrity, encryption, key exchange (VTP-spec-v0.1 §16) | — | RFC-0003 §4.1 (REQUIRED flag mechanism) | 🔲 Not started | Deferred until core reliability protocol validated (per VTP-spec-v0.1 §16's own stated sequencing) |
| VTP-PHY-comparison *(planned)* | Modulation scheme benchmarking (AFSK/PSK/chirp) | — | VTP-spec-v0.1 §4 | 🔲 Not started | Follows Phase 0/3 channel characterization work |

**Rule:** any change to a shipped RFC's normative content (not typo fixes) MUST bump its version and get an entry in `docs/DECISIONS.md` (Part 13). RFCs are never silently edited.

---

## Part 4 — Development Phases

```
Phase 0 — Research
    ↓
Phase 1 — Protocol           ← RFC-0003 + RFC-0004 (this work), current phase boundary
    ↓
Phase 2 — Simulator
    ↓
Phase 3 — Physical Layer
    ↓
Phase 4 — Reference Library (vtp-core hardening)
    ↓
Phase 5 — Android Client
    ↓
Phase 6 — Real Call Testing
    ↓
Phase 7 — Optimization
    ↓
Phase 8 — Deployment
```

| Phase | Objective | Deliverables | Complexity | Key risks | Exit criteria | Dependencies |
|---|---|---|---|---|---|---|
| **0 — Research** | Understand the channel we're building for | PRD, initial channel-constraint assumptions (VTP-spec-v0.1 §1) | Low | Wrong assumptions about codec behavior baked into early design | PRD approved, constraints documented | None |
| **1 — Protocol** | A mathematically complete, interop-safe protocol spec | VTP-spec v0.1, DESIGN-REVIEW, RFC-0003, RFC-0004 | High | Undefined states / silent divergence between future implementations (the entire reason this phase exists) | All items in DESIGN-REVIEW §14 "must fix" list resolved and traceable (done — see RFC-0003/0004 traceability tables); SAFE/LIVE properties argued | Phase 0 |
| **2 — Simulator** | Prove the protocol against a virtual lossy/adversarial channel before real hardware exists | `vtp-simulator`: configurable loss/reorder/duplicate/BER injection; fuzz harness exercising RFC-0003/0004 state tables directly | Medium | Simulator not representative of real channel behavior (mitigated by Phase 0/3 characterization feeding back in) | `vtp-core` passes simulator fuzzing with zero SAFE-1–4 violations across N adversarial runs | Phase 1 |
| **3 — Physical Layer** | Empirically choose a modulation scheme | `vtp-phy` experiments: AFSK/PSK/chirp candidates benchmarked on real or simulated codec round-trips, BER/PER/throughput data | High (research-heavy, timeline-uncertain by nature) | Real cellular codecs behave worse than any lab simulation predicts | A PHY candidate meets minimum throughput/reliability bar over a real codec pass | Phase 0 (channel characterization), can run parallel to Phase 2 |
| **4 — Reference Library** | Harden `vtp-core` from "passes simulator" to "production-shaped library" | Stable public API, packaged library, documentation, versioned releases | Medium | API churn once Android integration reveals awkward interfaces | `vtp-core` v1.0 tagged, API frozen pending only bugfixes | Phases 2, 3 |
| **5 — Android Client** | Working reference app | Android app: PHY implementation using Phase 3's winning scheme, UI to start/monitor/receive transfers | Medium–High | Android audio-path quirks (AEC, background audio permissions) not visible in simulation | App sends and receives a small payload between two physical Android devices over a live call | Phase 4 |
| **6 — Real Call Testing** | Validate over actual carrier infrastructure | Test log across multiple carriers/networks/codec configurations (AMR-NB/WB, EVS) | High (external variables, hardest phase to fully control) | Carrier-specific codec/AGC/VAD behavior invalidates lab assumptions | ≥1 documented successful transfer per target carrier/codec combination | Phase 5 |
| **7 — Optimization** | Improve real-world throughput/reliability based on Phase 6 data | Backoff-algorithm tuning (VTP-spec-v0.1 §13), FEC scheme selection finalized, header-compression prototype (DESIGN-REVIEW §3.1 option 2) if still warranted | Medium | Optimizing against too-small a sample of real-call data | Measured throughput improvement documented against Phase 6 baseline | Phase 6 |
| **8 — Deployment** | Ship | Public release, versioned artifacts, documentation for third-party implementers | Low–Medium | Documentation insufficient for genuine third-party interop (the portfolio/standards goal) | External reviewer (or a second independent implementation) can interoperate using only published docs | Phase 7 |

---

## Part 5 — Milestones

| Milestone | Phase | Deliverables | Demo | Tests | Documentation | Expected output |
|---|---|---|---|---|---|---|
| M0.1 | 0 | PRD | — | — | PRD.md | Approved requirements doc |
| M1.1 | 1 | VTP-spec v0.1 | — | — | VTP-spec-v0_1.md | Baseline architecture |
| M1.2 | 1 | DESIGN-REVIEW v0.1 | — | — | DESIGN-REVIEW-v0_1.md | Gating list of blocking fixes |
| M1.3 | 1 | RFC-0003, RFC-0004 | Walkthrough of state tables against DESIGN-REVIEW's flagged scenarios (glare, symmetric FIN, ACK loss) | Manual trace of SAFE-1–4 / LIVE-1–3 arguments against tables | RFC-0003/0004 (this deliverable) | Complete, implementation-ready protocol spec |
| M2.1 | 2 | `vtp-simulator` v0.1 | Run a scripted lossy-channel session end-to-end, print state trace | Fuzz suite: random loss/reorder/dup sequences | `docs/RFC/` cross-referenced test plan | Zero invariant violations over N runs |
| M3.1 | 3 | PHY candidate comparison report | Play back a modulated-then-demodulated bitstream through a simulated codec pass | BER/PER measurement suite | `VTP-PHY-comparison.md` | Chosen PHY candidate with data to justify it |
| M4.1 | 4 | `vtp-core` v1.0 | — | Full unit + integration suite (Part 9) | API docs, module READMEs | Tagged, stable release |
| M5.1 | 5 | Android app alpha | Live demo: two devices, one call, one small image sent | Manual device-pair test log | App README, setup guide | Working point-to-point transfer |
| M6.1 | 6 | Real-call test log | Recorded successful real-carrier transfer | Carrier/codec test matrix | `experiments/real-call-log.md` | Evidence the protocol survives a real network |
| M7.1 | 7 | Optimization report | Before/after throughput comparison | Regression suite vs. M6.1 baseline | `docs/DECISIONS.md` entries per tuning change | Measurable improvement |
| M8.1 | 8 | v1.0 public release | Public demo | Full suite green on release branch | Release notes, third-party implementer guide | Shipped artifact |

---

## Part 6 — Repository Layout

```
voicepix/
│
├── PROJECT_BLUEPRINT.md     ⭐ Read first — this file
├── README.md                  Short public-facing intro, links to PROJECT_BLUEPRINT.md
│
├── docs/
│   ├── PRD.md                 Product requirements (Part 1 source)
│   ├── ROADMAP.md             Rendered/expanded version of Part 4, kept in sync
│   ├── CHANGELOG.md           Part 13 changelog
│   ├── DECISIONS.md           Part 13 decision log — every non-trivial choice, dated, with rationale
│   ├── RISKS.md                Part 12 risk register, living document
│   └── RFC/
│       ├── VTP-spec-v0_1.md
│       ├── DESIGN-REVIEW-v0_1.md
│       ├── RFC-0003-Session-Management.md
│       ├── RFC-0004-Reliability-And-Verification.md
│       ├── RFC-0005-Payload-Envelope.md          (future)
│       └── RFC-0006-Security-Profile.md          (future)
│
├── specs/
│   └── packet-header-v0_2.md   Frozen, generated-from-RFC wire-format reference (single source for header byte layout, kept separate from prose RFCs so implementers can diff wire format changes without diffing prose)
│
├── vtp-core/                   Platform-agnostic protocol library — see §2.5 for module map
│   ├── session/
│   ├── reliability/
│   ├── framing/
│   ├── fec/
│   ├── sync/
│   ├── payload/
│   ├── phy_iface/
│   └── tests/
│
├── vtp-simulator/               Virtual lossy channel + fuzz harness (Phase 2)
│
├── vtp-phy/                     Real audio modem implementations (Phase 3)
│   ├── afsk/
│   ├── psk/
│   └── chirp/
│
├── android/                     Reference client (Phase 5)
│
└── experiments/                 Throwaway research code — never a dependency of anything else (§2.6)
```

### Folder rules

- Nothing outside `vtp-core/` may be imported *by* `vtp-core/` (§2.6).
- `specs/` is generated/curated to mirror the RFCs' normative wire-format content exactly — if `specs/` and `docs/RFC/` ever disagree, that is a bug to fix immediately, not a judgment call.
- `experiments/` code is explicitly allowed to be messy, unreviewed, and short-lived. Nothing else in the repo may depend on it. Promote code out of `experiments/` (with review) when it's ready to become a real module.

---

## Part 7 — Task Tracker

Hierarchy: **Phase → Epic → Feature → Task → Subtask**. Every task carries Description / Status / Dependencies / Priority. This section is a live checklist — update it as work happens; do not let it drift from reality (see Part 14).

### Phase 1 — Protocol *(current phase)*

- **Epic: Session Management (RFC-0003)** — Status: ✅ Complete
  - Feature: Handshake glare resolution — Status: ✅ | Deps: none | Priority: P0
    - Task: Nonce tie-break rule — ✅
    - Task: Equal-nonce fallback rule — ✅
  - Feature: Capability negotiation — Status: ✅ | Deps: none | Priority: P0
    - Task: Mandatory/optional table — ✅
    - Task: TLV CAPS encoding — ✅
  - Feature: Termination — Status: ✅ | Deps: none | Priority: P0
    - Task: Symmetric-close short-circuit — ✅
    - Task: Bounded TERMINATING timeout — ✅

- **Epic: Reliability (RFC-0004)** — Status: ✅ Complete
  - Feature: Sequence number space derivation — Status: ✅ | Deps: RFC-0003 header v0.2 | Priority: P1
  - Feature: Header efficiency analysis — Status: ✅ | Deps: RFC-0003 header v0.2 | Priority: P1
  - Feature: SACK redundancy (closes ACK-loss deadlock risk) — Status: ✅ | Deps: none | Priority: P0
  - Feature: Formal verification (safety/liveness/deadlock-freedom) — Status: ✅ | Deps: all above | Priority: P0

- **Epic: RFC-0005 Payload Envelope** — Status: 🔲 Not started | Priority: P2
  - Feature: Logical Transfer ID / Part Index — Status: 🔲 | Deps: RFC-0003/0004 accepted | Priority: P2

### Phase 2 — Simulator *(not started)*

- **Epic: vtp-simulator core** — Status: 🔲 | Deps: `vtp-core` session/reliability modules exist | Priority: P0
  - Feature: Loss/reorder/duplicate injection — 🔲
  - Feature: Fuzz harness driving RFC-0003/0004 tables — 🔲
  - Feature: Invariant assertions (SAFE-1–4, INV-S*, INV-T*) wired as runtime checks — 🔲

*(Phases 3–8 remain unpopulated placeholders until their preceding phase's exit criteria are met — do not pre-plan tasks for a phase whose prerequisites aren't done; re-derive tasks from that phase's objective in Part 4 when it starts, since premature task lists tend to be wrong.)*

---

## Part 8 — Coding Standards

- **Naming conventions:** modules/packages lowercase-with-underscores (`vtp_core`, matching the repo folder where the language requires it); types PascalCase; functions/variables snake_case or camelCase per target-language convention (be consistent *within* a module, not necessarily across languages if `vtp-core` and `android` differ); RFC-defined field names (`session_id`, `attempt_counter`, etc.) MUST be used verbatim in code — no silent renaming that would make code-to-spec tracing harder.
- **Folder conventions:** one module = one folder, matching §2.5's module map exactly. No module spans multiple top-level folders.
- **Documentation requirements:** every public function in `vtp-core` MUST cite the RFC section it implements (e.g., `# Implements RFC-0004 §1.1 TX_WAIT_ACK`). This is not optional — it's what makes the spec-to-code trace usable by a future contributor (or AI) who wasn't part of the design conversation.
- **Testing requirements:** every state-table row in RFC-0003 §7–§8 and RFC-0004 §1.1–§1.2 MUST have a corresponding unit test asserting (state, event) → (action, next state). No table row ships untested.
- **Git strategy:** trunk-based with short-lived feature branches; `main` is always releasable for whatever the current phase's exit criteria define as "releasable."
- **Branch strategy:** `phase-N/<feature-slug>` naming (e.g., `phase-2/loss-injection`); branches merge to `main` via PR, never direct push.
- **Commit message format:** `<module>: <imperative summary>` first line (e.g., `session: implement glare tie-break per RFC-0003 §5`), body references the RFC section and, if applicable, the DESIGN-REVIEW item it closes.

---

## Part 9 — Testing Strategy

| Test category | Scope | Phase introduced | Tooling notes |
|---|---|---|---|
| Unit testing | Every state-table row (Part 8); pure functions (CRC, header pack/unpack, sequence-space math) | 1→4 | Table-driven tests directly transcribed from RFC-0003/0004 tables |
| Integration testing | Full session lifecycle within `vtp-core`, no real channel (loopback) | 4 | Exercises SYNC→...→CLOSED happy path plus each RFC-0003 §10 recovery scenario |
| Simulator testing | `vtp-core` against `vtp-simulator`'s adversarial channel | 2, ongoing after | Fuzzing with seeded randomness for reproducibility; asserts SAFE-1–4 never violated |
| BER testing | PHY candidates' raw bit-error-rate under simulated/real codec passes | 3 | Feeds Phase 3 exit criteria numbers |
| PER testing | Packet-error-rate (post-FEC) under the same conditions | 3 | Distinguishes "FEC recovers it" from "ARQ has to" |
| Stress testing | Sustained high-loss, rapid reconnect/glare, maximum window/fragment counts | 2, 4 | Targets exactly the scenarios DESIGN-REVIEW flagged as blocking |
| Real call testing | Actual carrier calls, multiple codecs (AMR-NB/WB, EVS) | 6 | Logged per Part 5 M6.1, feeds Part 13 experiment log |
| Performance benchmarks | Throughput vs. theoretical channel capacity, header overhead ratio in practice vs. RFC-0004 §3's predicted ratios | 7 | Validates or corrects the analytical numbers in RFC-0004 §3 with real data |

---

## Part 10 — Deployment Plan

- **Local development:** `vtp-core` builds and runs its full unit+integration suite with no external dependencies (no PHY, no Android toolchain needed) — this is a direct consequence of the §2.6 dependency graph and should be treated as a standing requirement, not an aspiration.
- **CI/CD:** every PR runs unit + integration + simulator-fuzz suites for any module it touches; `vtp-phy`/`android` changes additionally run their own platform-specific build; nothing merges to `main` red.
- **Android builds:** standard Gradle build off `android/`, depending on a pinned `vtp-core` release (not a floating `main` reference) once `vtp-core` reaches M4.1.
- **Releases:** each of `vtp-core`, `vtp-phy`, `android` is versioned and released independently once past Phase 4; `vtp-core` is the one library third parties would consume, so its versioning is the most conservative (semver, breaking wire-format changes are major bumps per RFC-0003 §2.2's policy).
- **Versioning:** protocol wire-format version (RFC-defined, e.g. "v0.2") is distinct from library/software version (semver) — do not conflate the two in release notes.
- **Artifact management:** tagged releases produce a changelog entry (Part 13) and, from Phase 8 onward, published build artifacts (Android APK, `vtp-core` package) alongside the RFC snapshot that version was built against, so any released artifact is reproducibly traceable to an exact spec version.

---

## Part 11 — Research Roadmap

| Research question | Status | How it will be validated |
|---|---|---|
| Real achievable throughput/latency on carrier voice codecs (AMR-NB/WB, EVS) | Open | Phase 0/3 channel characterization harness; feeds RFC-0004 §2's `T_pkt`/`MPL` assumptions for re-derivation |
| Which modulation scheme (AFSK/PSK/chirp) performs best on this channel | Open | Phase 3 PHY candidate comparison (BER/PER/throughput benchmarks) |
| Which FEC scheme (Reed–Solomon, convolutional, concatenated) suits the real error pattern | Open | Phase 3, informed by measured burst-vs-random error characteristics (VTP-spec-v0.1 §10.1) |
| Is full-duplex AEC-safe on real devices? | Open | Dedicated AEC interference test in Phase 5/6, per VTP-spec-v0.1 §11.1 |
| What backoff algorithm (AIMD vs. step function) fits observed channel-quality variance? | Open | Phase 7, using Phase 6 real-call data (VTP-spec-v0.1 §13) |
| Is 16-byte fixed header overhead acceptable in practice, or does header compression (DESIGN-REVIEW §3.1 option 2) become necessary? | Open, analytically bounded (RFC-0004 §3) | Phase 7, compare measured vs. predicted overhead ratios |
| Is in-band DH key exchange channel-time-viable, or is pre-shared passphrase the only realistic option? | Open (DESIGN-REVIEW §13.2) | RFC-0006 security-profile work, after Phase 6 real throughput numbers exist |
| Does the derived sequence-number-space minimum (§RFC-0004 §2, ~48) still hold once real `W_max`/RTT/retry numbers replace the assumed ones? | Open, formula already written down (not re-guessed) | Re-run the RFC-0004 §2 derivation with Phase 6 empirical numbers |

---

## Part 12 — Risk Register

| Risk | Category | Likelihood | Impact | Mitigation |
|---|---|---|---|---|
| Real carrier codecs (AGC/VAD/comfort-noise) distort the signal worse than any lab model predicts | Technical | Medium | High | Phase 0/3 channel characterization before committing to a PHY; VTP-spec-v0.1 §1 already assumes distortion, not just loss |
| Undefined protocol behavior causes silent interop divergence between independently-built implementations | Protocol | Low (was High pre-RFC-0003/0004) | High | Closed by RFC-0003/0004's total state tables + SAFE-4; residual risk only from implementation bugs, not spec ambiguity — mitigated further by Part 9's table-driven test requirement |
| Deadlock/livelock in a real deployment despite formal arguments | Protocol | Low | High | RFC-0004 §10's arguments are structured but not machine-checked; §11's TLA+/Promela roadmap is the mitigation path, recommended before/parallel to Phase 4 |
| Carrier network operators flag or throttle unusual in-band audio patterns as abuse/fraud signals | Legal / Platform | Unknown (unresearched) | Medium–High | Add to Phase 6 research scope explicitly; no mitigation exists yet — flagged here rather than assumed away |
| Android platform restricts raw audio-path access needed for L1 (permissions, background-call audio APIs changing across OS versions) | Platform | Medium | Medium | Phase 5 spike early on target Android API levels before full client build |
| Scope creep: security profile (RFC-0006) or payload envelope (RFC-0005) work bleeds into core protocol phases before it's needed | Technical / Process | Medium | Low–Medium | Explicit non-goals (Part 1.5) and phase gating (Part 4) — RFC-0005/0006 are intentionally deferred, not forgotten |
| Research phases (0, 3, 6) have inherently uncertain timelines | Research | High | Medium | Phase complexity explicitly marked "High/timeline-uncertain" in Part 4; downstream phases are gated on exit criteria, not calendar dates |

---

## Part 13 — Progress Log

Four separate logs, each with its own file under `docs/` (Part 6) and its own required format. Do not mix entries between logs.

### 13.1 Changelog format (`docs/CHANGELOG.md`)

```
## [RFC-0004 v0.2] - YYYY-MM-DD
### Added
- Formal derivation of sequence number space (§2)
### Changed
- Header CRC widened 8→16 bits (§3)
### Fixed
- ACK-loss deadlock risk (§6.2)
```

### 13.2 Decision log format (`docs/DECISIONS.md`)

```
## DEC-0001 — Widen Session ID to 32 bits, derive from both nonces
Date: YYYY-MM-DD
Context: DESIGN-REVIEW §4.1/§4.2 — 16-bit ID undersized, no replay protection
Decision: 32-bit ID = FNV1a32(nonce_I || nonce_R)
Alternatives considered: [see RFC-0003 §4.1's own alternatives table]
Consequence: +2 bytes fixed header (RFC-0004 §3)
```

Every entry MUST reference the RFC section and, if applicable, the review item it resolves — mirrors the traceability-table convention already used in RFC-0003/0004.

### 13.3 Experiment log format (`experiments/*.md`, one file per experiment)

```
## EXP-0001 — AFSK vs PSK BER comparison over simulated AMR-NB pass
Date / Hypothesis / Method / Raw results / Interpretation / Next experiment
```

### 13.4 Benchmark log format

Tabular, one row per benchmark run: `date | commit | metric | value | target (from RFC or Phase exit criteria) | pass/fail`.

### 13.5 Failure log format

```
## FAIL-0001 — [short description]
What was attempted / What happened / Root cause / Which invariant or exit criterion it violated / Fix or follow-up
```

### 13.6 Lessons learned

A running, append-only section (in `docs/DECISIONS.md` or its own file) of one-paragraph retrospective notes tied to a phase or milestone — freeform, but must be dated and must not overwrite prior entries.

---

## Part 14 — AI Continuation Guide

**Read this section first if you are an AI assistant joining this project without prior conversation history.**

### 14.1 What this project is

VoicePix builds VTP, a transport protocol for sending arbitrary binary data (images, files) over the audio path of a normal cellular voice call, with no internet connectivity required. It is organized as a layered protocol (L1–L6) with a strict PHY-agnostic boundary, developed RFC-first: the protocol is specified and formally reviewed *before* any implementation code is written.

### 14.2 Current progress (update this subsection every time progress changes — do not let it go stale)

- **Current phase:** Phase 1 — Protocol. RFC-0003 and RFC-0004 are complete.
- **Current milestone:** M1.3 complete. Next milestone is M2.1 (`vtp-simulator` v0.1), which starts Phase 2.
- **Completed work:** PRD, VTP-spec v0.1, DESIGN-REVIEW v0.1 (adversarial pass), RFC-0003 (Session Management, v0.2 header + full state tables), RFC-0004 (Reliability + formal verification section).
- **Pending work:** No code has been written yet. `vtp-core` does not exist. Phase 2 (`vtp-simulator`) is the next concrete engineering task, but per Part 4's dependency chain, it depends on at least the `session/` and `reliability/` modules of `vtp-core` existing — so in practice the very next task is beginning `vtp-core` implementation of RFC-0003/0004's state tables, with `vtp-simulator` built alongside/immediately after to validate it.

### 14.3 Authoritative documents, in priority order

1. **This file** — process, structure, current status.
2. **`docs/RFC/RFC-0003-Session-Management.md`** and **`docs/RFC/RFC-0004-Reliability-And-Verification.md`** — the actual normative protocol spec. When in doubt about *any* protocol behavior, these two documents are authoritative, not memory of past conversations, not VTP-spec-v0.1 (which they supersede field-by-field), and not this blueprint's prose summaries of them (which are for orientation only — always check the RFC itself before implementing).
3. **`docs/RFC/DESIGN-REVIEW-v0_1.md`** — historical context for *why* RFC-0003/0004 look the way they do. Useful for understanding rationale, not for normative rules (those live in the RFCs).
4. **`docs/RFC/VTP-spec-v0_1.md`** — original architecture and layering philosophy, still authoritative for anything RFC-0003/0004 don't override (e.g., the L1–L6 layer boundaries, PHY interface contract, payload envelope shape).
5. **`docs/DECISIONS.md`** — why any given non-obvious choice was made, if it's not self-evident from the RFC.
6. **Current source code** — ground truth for what's actually implemented, which may lag the RFCs (check `docs/CHANGELOG.md` for what's landed).

### 14.4 Coding conventions

See Part 8 in full. The single most important rule: **every implemented state-table row must cite its RFC section in a code comment, and have a corresponding unit test.** This is what keeps a future contributor (human or AI) able to trust that code matches spec without re-deriving it from scratch.

### 14.5 How to continue development

1. Check §14.2 above for current phase/milestone — do not assume progress beyond what's stated there.
2. Read the RFC section(s) relevant to the task before writing any code.
3. If the task requires a protocol decision not already covered by an existing RFC, **stop and write the decision into an RFC or `docs/DECISIONS.md` first** — do not embed undocumented protocol choices directly in code. This project's entire methodology (Phase 1's whole point) is spec-before-code.
4. Write the state-table-to-test mapping required by Part 8 before or alongside the implementation, not after.
5. Update Part 5 (Milestones), Part 7 (Task Tracker), §14.2 (this section), and the appropriate Part 13 log, in that order, once work lands. **Update this blueprint before ending your turn on any substantive task** — per this document's own opening instruction, it is the permanent operating manual and must not drift from reality.

### 14.6 What NOT to do

- Do not start Phase 5 (Android) work before Phase 4 exit criteria are met — the phase ordering in Part 4 encodes real dependency reasoning (e.g., you cannot sensibly benchmark a PHY choice in an Android app before `vtp-core`'s reliability layer is stable), not an arbitrary sequence.
- Do not add mandatory encryption, multi-transfer chaining, or any other explicitly-deferred feature (Part 1.5, RFC index's "planned, not started" rows) into core protocol work without first raising it as its own RFC.
- Do not treat this blueprint's prose descriptions of protocol behavior (Parts 1–2) as normative — they are orientation copy. The RFCs are normative. If this blueprint and an RFC ever disagree, the RFC is right and this file has a bug that needs fixing.
