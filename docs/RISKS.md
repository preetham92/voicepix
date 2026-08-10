# VoicePix — Risk Register

| ID | Risk | Impact | Likelihood | Mitigation / Validation | Status |
|---|---|---:|---:|---|---|
| RISK-001 | Cellular speech codecs destroy arbitrary modulation | Critical | High | Real codec/channel characterization; BER/PER testing | Open |
| RISK-002 | AEC/noise suppression removes data tones | Critical | High | Half-duplex default; real-device experiments | Open |
| RISK-003 | Achievable throughput is too low for useful images | High | High | Aggressive payload budgeting; PHY comparison | Open |
| RISK-004 | FEC overhead overwhelms useful payload | High | Medium | Benchmark FEC candidates against measured errors | Open |
| RISK-005 | Real carrier behavior differs from simulator | Critical | High | Real-call test matrix across codecs/carriers | Open |
| RISK-006 | State-machine implementation diverges from RFC | High | Medium | Table-driven tests for every normative transition | Open |
| RISK-007 | Lost control packets cause stalls | High | Medium | Redundant SACK state and bounded timers | Addressed in RFC-0004 |
| RISK-008 | Simultaneous handshake initiation causes divergence | High | Medium | Nonce tie-break | Addressed in RFC-0003 |
| RISK-009 | Wire-format ambiguity creates interoperability failures | High | Medium | RFC-first process and frozen wire-format artifacts | Open until implementation validation |
| RISK-010 | Optional security is vulnerable to downgrade/replay | High | Medium | REQUIRED capability flags; dedicated future security RFC | Partially addressed |
| RISK-011 | Python prototype becomes a production dependency | Medium | Medium | Keep experiments separate; core implemented in Rust | Controlled |
| RISK-012 | Project scope expands faster than validation | High | Medium | Phase exit criteria and no premature future-phase implementation | Controlled |
