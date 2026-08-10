# VoicePix Transport Protocol (VTP) — Specification Draft v0.1

**Status:** Draft / superseded field-by-field by RFC-0003 and RFC-0004  
**Category:** Experimental Communications Protocol

> This document is retained as the original architectural baseline. RFC-0003 and RFC-0004 are authoritative wherever they define newer normative behavior.

## 0. Abstract

VTP defines a layered protocol for transporting arbitrary binary payloads through the audio path of a conventional cellular voice call without relying on internet connectivity. The protocol treats the voice channel as a narrowband, lossy, codec-mediated transport medium and separates application payloads, session management, reliability, framing, synchronization/FEC, and modulation.

## 1. Design Philosophy

The channel is assumed to be hostile and adaptive. Cellular voice paths can apply speech codecs, filtering, AGC, noise suppression, echo cancellation, voice activity detection, comfort noise, jitter buffering, and packet-loss concealment.

The channel is also scarce. Throughput may be low and latency high, so protocol overhead, retransmission, and flow-control decisions must be justified against channel time.

The physical layer is deliberately replaceable. VTP does not assume AFSK, PSK, chirp, or any other modulation until experiments provide evidence.

## 2. Terminology

- **Session:** one logical VTP connection between two endpoints.
- **Endpoint:** one participant in a VTP session.
- **Frame:** data unit at or below the packet layer.
- **Packet:** structured VTP protocol data unit.
- **Fragment:** a portion of an application payload.
- **PHY:** physical modulation/demodulation subsystem.
- **RTT:** round-trip time.

## 3. Protocol Stack

```text
L6 Application / Payload
L5 Session & Negotiation
L4 Reliability
L3 Packet / Framing
L2 Synchronization & FEC
L1 Physical / Modulation
```

### Layer responsibilities

| Layer | Responsibility |
|---|---|
| L6 | Payload type, serialization, compression, fragmentation/reassembly |
| L5 | Session setup, teardown, capabilities, versioning |
| L4 | Sequencing, ACK/NACK, retransmission, flow control |
| L3 | Packet structure and framing |
| L2 | Synchronization, integrity, FEC |
| L1 | Bitstream/audio conversion |

## 4. PHY Abstraction

The PHY is a replaceable component. The conceptual interface is:

```text
PHY.transmit(bitstream)
PHY.receive()
PHY.get_channel_estimate()
PHY.max_symbol_rate()
PHY.get_capabilities()
```

The actual modulation algorithm is an experimental decision rather than a protocol requirement.

## 5. Session Lifecycle

```text
DISCOVERY/SYNC
      ↓
HANDSHAKE
      ↓
CAPABILITY NEGOTIATION
      ↓
DATA TRANSFER
      ↓
TERMINATION
```

A transfer is explicitly initiated by the application. VTP does not attempt to automatically distinguish speech from data during a call.

## 6. Reliability

The original design proposed selective-repeat ARQ with a small sliding window combined with per-packet FEC. Stop-and-wait was considered too inefficient; Go-Back-N was considered wasteful on a scarce lossy channel; pure FEC was considered too expensive without measured channel data.

ACK/SACK and NACK behavior was later refined in RFC-0004 to address control-packet loss and false-positive retransmission.

## 7. Packet Structure

The original v0.1 packet contained:

```text
Version
Packet Type
Session ID
Sequence Number
Flags
Fragment Index
Fragment Total
Payload Length
Payload Type Tag
Header CRC
Payload
Payload CRC/FEC
```

Field widths were subsequently revised in RFC-0003/RFC-0004 after adversarial review and overhead analysis.

## 8. Packet Types

Initial packet types included:

- SYNC
- SESSION_INIT
- SESSION_ACK
- CAPS
- CAPS_ACK
- DATA
- ACK
- NACK
- KEEPALIVE
- FIN
- FIN_ACK
- RST

## 9. Capability Negotiation

Endpoints advertise protocol versions, FEC schemes, payload types, maximum payload size, duplex support, compression support, and optional encryption support. Later RFC work adds explicit mandatory/optional semantics and TLV extensibility.

## 10. Error Detection and Correction

CRC is used for integrity detection. FEC is intentionally pluggable. Candidate algorithms include Reed-Solomon and convolutional coding. Final selection is driven by measured error characteristics.

## 11. Duplex

Half-duplex was identified as the safe baseline because echo cancellation and other audio processing can interfere with simultaneous arbitrary signals. Full-duplex remains an experimental capability.

## 12. Payload Abstraction

VTP was designed to carry arbitrary binary data rather than images only. The first application is image transfer, but the payload layer can later support text, files, telemetry, or other binary formats.

## 13. Security

CRC is not a security mechanism. Encryption and authentication were intentionally left as future capability-negotiated functionality, with a future security profile planned.

## 14. Deferred Decisions

The original v0.1 intentionally deferred:

- modulation algorithm
- FEC algorithm
- exact CRC parameters
- final MTU/header widths
- full-duplex default
- adaptive backoff details
- encryption/key exchange

These decisions are to be resolved by experiment or later RFCs rather than silently embedded in code.
