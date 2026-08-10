# VoicePix — Changelog

All protocol changes are traceable to the RFCs and decision log. Normative RFC changes require a version bump.

## [Unreleased]

### Added
- Initial repository documentation set.
- Rust implementation workspace setup.

## [RFC-0004 v0.2] — 2026-08-07

### Added
- Formal sequence-number-space derivation.
- Transfer TX/RX state-machine specification.
- Safety and liveness properties.
- Deadlock/livelock analysis.
- Header-efficiency analysis.

### Changed
- Reliability behavior defined around redundant/cumulative SACK state.
- NACK behavior includes gap-persistence handling.

### Fixed
- ACK-loss deadlock risk.
- Previously unsubstantiated sequence-space sizing.

## [RFC-0003 v0.2] — 2026-08-07

### Added
- Handshake glare resolution.
- Full session state tables.
- Capability negotiation with TLV encoding.
- Half-duplex `TURN_YIELD` behavior.
- Symmetric-close handling.
- Bounded termination behavior.

### Changed
- Protocol version represented by a full byte.
- Session ID widened to 32 bits and derived from both handshake nonces.
- Header CRC widened to 16 bits.

## [VTP-spec v0.1] — 2026-08-07

### Added
- Initial layered VTP architecture.
- PHY abstraction.
- Session lifecycle.
- Generic payload abstraction.
- Initial reliability strategy.
