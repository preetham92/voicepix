# VoicePix — Product Requirements Document

**Product Name:** VoicePix (working title)  
**Protocol Name:** VTP — VoicePix Transport Protocol  
**Status:** v1.0 baseline requirements

## 1. Product Overview

VoicePix is a research-driven communication platform whose goal is to enable image and other binary-data transmission over a standard cellular voice call without requiring internet connectivity during the transfer.

The vision is to transform a traditional voice call into a medium capable of carrying visual information while preserving the normal calling experience.

VoicePix explores whether the audio path available during a regular cellular voice call can transport encoded digital information without relying on mobile data, Wi-Fi, MMS, RCS, Bluetooth, or another parallel data channel.

## 2. Problem Statement

When two people are on a normal cellular call without internet access, there is no practical way to instantly share visual information such as:

- Photos
- Documents
- QR codes
- Receipts
- Handwritten notes
- Maps
- Screenshots

VoicePix explores making the voice call itself the transport medium for that information.

## 3. Vision

A user remains on a normal phone call, selects an image, and initiates a VoicePix transfer. The receiving endpoint remains on the call while the system reconstructs and displays the image.

The intended experience is a natural extension of a voice conversation rather than a switch to an internet-based messaging service.

## 4. Core Idea

VoicePix treats the voice call as a narrowband, lossy, codec-mediated communication channel. Visual data is transformed into a compact binary representation, protected against channel errors, framed into protocol packets, and ultimately converted by a pluggable physical layer into audio suitable for the voice channel.

The receiver performs the inverse process.

## 5. Scope

### In scope

- Point-to-point data transfer during an active cellular voice call
- Image transfer as the first application payload
- Generic binary payload abstraction
- Session establishment and capability negotiation
- Reliability, acknowledgements, retransmission, and flow control
- Fragmentation and reassembly
- Pluggable FEC
- Pluggable synchronization
- Pluggable PHY/modulation
- Simulated lossy-channel validation
- Android reference client
- Real-call experimentation and measurement

### Out of scope for the initial protocol

- Automatic data/speech detection
- Mandatory encryption
- Conference/multi-party calls
- Internet transport
- A fixed modulation algorithm before experimental comparison
- A fixed FEC algorithm before channel characterization

## 6. Target Users

- Users in low-connectivity or no-data situations
- Remote and rural users
- Emergency/offline communication scenarios
- Communications researchers
- Signal-processing engineers
- Networking/protocol engineers
- Developers experimenting with resilient communication

## 7. Functional Requirements

1. A user MUST be able to explicitly start a data transfer during an active call.
2. The endpoints MUST establish a VTP session before data transfer.
3. Endpoints MUST negotiate compatible capabilities.
4. Data MUST be fragmented into transportable packets.
5. Packets MUST have integrity protection.
6. The reliability layer MUST handle loss, duplication, and retransmission.
7. The receiver MUST reassemble the original application payload.
8. The application MUST be informed when a transfer succeeds or fails.
9. The implementation MUST be independent of the selected PHY.
10. The system MUST support deterministic simulation before real-call testing.

## 8. Non-Functional Requirements

- Protocol behavior must be deterministic under a seeded simulator.
- Protocol state transitions must be testable independently of audio I/O.
- Public protocol APIs must map to normative RFC sections.
- Every normative state-table row must have a corresponding test.
- The core library must not depend on Android, simulator, or PHY code.
- Wire-format changes must be versioned and documented.

## 9. Success Criteria

- RFC-defined safety/liveness properties hold under adversarial simulator testing.
- Two independently instantiated VTP endpoints do not diverge under simulated loss/reorder/duplication.
- A small compressed image can be transferred successfully over at least one documented real cellular-call configuration.
- The complete RFC, verification, experiment, and implementation trail is understandable without access to the original conversation.

## 10. Long-Term Vision

VTP should become a reusable, documented transport protocol rather than a private application wire format. Future implementations may target Android, desktop, embedded devices, or other systems that have access to a voice-only communication channel.
