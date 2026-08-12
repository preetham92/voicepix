# VoicePix

VoicePix is an experimental research project that explores transporting binary data over a standard cellular voice call. The goal is to enable a phone call to carry images and other payloads without requiring internet, MMS, RCS, or a parallel data channel.

This repository contains the core protocol library, a protocol simulator, design documents, and the foundation for future physical-layer and Android reference implementations.

## What this project is

- **VTP (VoicePix Transport Protocol):** a layered, PHY-agnostic protocol for carrying binary payloads through a voice call.
- **vtp-core:** the protocol core containing session management, framing, and reliability logic.
- **vtp-simulator:** a Rust simulator for testing VTP over lossy, reordered, or duplicated channel conditions.
- **docs:** product requirements, architecture, risk register, roadmap, and RFC-style design documentation.
- **android:** a placeholder for the Android reference client and future audio integration work.

## Why this matters

VoicePix is built for low-connectivity and offline communication scenarios where standard mobile data is unavailable or unreliable. It aims to make the voice channel itself a usable transport for small visual or binary payloads.

## Current status

- Protocol design is actively documented in `docs/PRD.md`, `docs/ROADMAP.md`, and RFCs under `docs/RFC/`.
- `vtp-core` is the protocol implementation foundation.
- `vtp-simulator` provides a test harness for simulated voice-channel behavior.
- This repository is intended for open-source collaboration, experimentation, and validation.

## Repository layout

- `Cargo.toml` — workspace manifest for `vtp-core` and `vtp-simulator`.
- `vtp-core/` — Rust crate for protocol core logic.
- `vtp-simulator/` — Rust crate for simulation and channel validation.
- `android/` — Android client placeholder and future work.
- `docs/` — product, architecture, risk, and roadmap documentation.

## Getting started

### Prerequisites

- Rust toolchain installed (`rustup`, `cargo`)
- `cargo` should be able to build Rust workspace projects

### Build the workspace

From the repository root:

```bash
cargo build
```

### Run the simulator

```bash
cargo run -p vtp-simulator
```

### Run tests

```bash
cargo test
```

## How to work on this project

1. Read the documentation in `docs/` to understand the design, protocol assumptions, and planned phases.
2. Explore `vtp-core` first: it contains the protocol state machines, framing, and reliability layers.
3. Use `vtp-simulator` to validate how the protocol behaves under loss, reordering, and duplication.
4. Keep changes focused on the layered design:
   - core protocol logic belongs in `vtp-core`
   - simulation and validation belong in `vtp-simulator`
   - physical-layer experiments belong in dedicated modules or future crates
5. Add tests for every protocol behavior and state transition.

## Documentation

Key docs to read:

- `docs/PRD.md` — product requirements and core project goals
- `docs/ROADMAP.md` — planned phases and milestones
- `docs/RISKS.md` — risks, likelihood, and mitigations
- `docs/DECISIONS.md` — architectural decision log
- `docs/RFC/VTP-spec-v0_1.md` — protocol specification baseline
- `docs/RFC/RFC-0003-Session-Management.md` — session protocol details
- `docs/RFC/RFC-0004-Reliability-And-Verification.md` — reliability and verification details

## Contributing

Contributions are welcome. Good first work includes:

- improving documentation and design clarity
- adding tests for protocol states and invariants
- extending the simulator with new channel models
- refining the `vtp-core` API and packet framing
- exploring physical-layer modulation candidates

If you contribute:

- follow the documented RFC and design-driven process
- keep protocol behavior deterministic and testable
- preserve the PHY-agnostic separation between layers
- keep the core library free of Android or simulator-specific dependencies

## License

This project is licensed under the MIT License.
