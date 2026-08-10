//! VTP packet framing.
//!
//! Implements the v0.2 packet header defined by RFC-0003 §2.
//!
//! The fixed header is 16 bytes.
//!
//! The payload type tag is intentionally opaque at this layer.
//! RFC-0003 §2.3 requires L3 to forward it without interpreting
//! or validating its registry membership.

use core::fmt;

/// VTP protocol major version.
pub const PROTOCOL_MAJOR: u8 = 0;

/// VTP protocol minor version.
pub const PROTOCOL_MINOR: u8 = 2;

/// Fixed VTP v0.2 header size in bytes.
///
/// Implements RFC-0003 §2.
pub const HEADER_SIZE: usize = 16;

/// Maximum payload length representable by the wire format.
pub const MAX_PAYLOAD_LENGTH: usize = u16::MAX as usize;

/// Packet types defined by VTP.
///
/// Implements RFC-0003 §2 and the packet-type registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum PacketType {
    Sync = 0x0,
    SessionInit = 0x1,
    SessionAck = 0x2,
    Caps = 0x3,
    CapsAck = 0x4,
    Data = 0x5,
    Ack = 0x6,
    Nack = 0x7,
    Keepalive = 0x8,
    Fin = 0x9,
    FinAck = 0xA,
    Rst = 0xB,
}

impl PacketType {
    /// Convert a wire value into a known packet type.
    ///
    /// Unknown values are rejected here because packet type is an
    /// L3 framing field. This is distinct from Payload Type, which
    /// MUST remain opaque at L3 under RFC-0003 §2.3.
    pub fn from_wire(value: u8) -> Option<Self> {
        match value {
            0x0 => Some(Self::Sync),
            0x1 => Some(Self::SessionInit),
            0x2 => Some(Self::SessionAck),
            0x3 => Some(Self::Caps),
            0x4 => Some(Self::CapsAck),
            0x5 => Some(Self::Data),
            0x6 => Some(Self::Ack),
            0x7 => Some(Self::Nack),
            0x8 => Some(Self::Keepalive),
            0x9 => Some(Self::Fin),
            0xA => Some(Self::FinAck),
            0xB => Some(Self::Rst),
            _ => None,
        }
    }

    /// Return the wire representation.
    pub const fn to_wire(self) -> u8 {
        self as u8
    }
}

/// Flags carried by every VTP packet.
///
/// Implements RFC-0003 §2.1.
///
/// Bits 6–7 are reserved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Flags(u8);

impl Flags {
    /// Bit 4: transfer the half-duplex floor.
    pub const TURN_YIELD: u8 = 1 << 4;

    /// Bit 5: indicates symmetric close.
    pub const SYMMETRIC_CLOSE: u8 = 1 << 5;

    /// Create flags from their wire representation.
    ///
    /// Reserved bits are preserved so a framing round-trip does not
    /// destroy information belonging to a future protocol revision.
    pub const fn from_bits(bits: u8) -> Self {
        Self(bits)
    }

    /// Return the raw wire representation.
    pub const fn bits(self) -> u8 {
        self.0
    }

    /// Test whether a flag is set.
    pub const fn contains(self, flag: u8) -> bool {
        self.0 & flag != 0
    }

    /// Set or clear a flag.
    pub fn set(&mut self, flag: u8, enabled: bool) {
        if enabled {
            self.0 |= flag;
        } else {
            self.0 &= !flag;
        }
    }
}

/// VTP v0.2 packet header.
///
/// Implements RFC-0003 §2.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PacketHeader {
    pub major_version: u8,
    pub minor_version: u8,
    pub packet_type: PacketType,
    pub session_id: u32,
    pub sequence_number: u16,
    pub flags: Flags,
    pub fragment_index: u8,
    pub fragment_total: u8,
    pub payload_length: u16,

    /// L6 payload type tag.
    ///
    /// This field is intentionally opaque to L3.
    pub payload_type: u8,
}

impl PacketHeader {
    /// Create a VTP v0.2 header.
    ///
    /// Implements RFC-0003 §2.
    pub fn new(
        packet_type: PacketType,
        session_id: u32,
        sequence_number: u16,
        flags: Flags,
        fragment_index: u8,
        fragment_total: u8,
        payload_length: u16,
        payload_type: u8,
    ) -> Self {
        Self {
            major_version: PROTOCOL_MAJOR,
            minor_version: PROTOCOL_MINOR,
            packet_type,
            session_id,
            sequence_number,
            flags,
            fragment_index,
            fragment_total,
            payload_length,
            payload_type,
        }
    }

    /// Serialize the header without the CRC.
    ///
    /// The returned buffer contains bytes 0–13 of the wire header.
    fn encode_without_crc(&self) -> [u8; 14] {
        let mut out = [0u8; 14];

        out[0] = (self.major_version << 4) | (self.minor_version & 0x0F);
        out[1] = self.packet_type.to_wire() & 0x0F;

        out[2..6].copy_from_slice(&self.session_id.to_be_bytes());
        out[6..8].copy_from_slice(&self.sequence_number.to_be_bytes());

        out[8] = self.flags.bits();

        out[9] = self.fragment_index;
        out[10] = self.fragment_total;

        out[11..13].copy_from_slice(&self.payload_length.to_be_bytes());

        // RFC-0003 §2.3: opaque at L3.
        out[13] = self.payload_type;

        out
    }

    /// Serialize the complete 16-byte header.
    ///
    /// Implements RFC-0003 §2 and R2.
    pub fn encode(&self) -> [u8; HEADER_SIZE] {
        let mut out = [0u8; HEADER_SIZE];

        let without_crc = self.encode_without_crc();
        out[..14].copy_from_slice(&without_crc);

        let crc = crc16_ccitt(&without_crc);
        out[14..16].copy_from_slice(&crc.to_be_bytes());

        out
    }

    /// Decode and validate a 16-byte header.
    ///
    /// Implements RFC-0003 §2 and global Rule R2.
    pub fn decode(bytes: &[u8]) -> Result<Self, FramingError> {
        if bytes.len() < HEADER_SIZE {
            return Err(FramingError::InsufficientHeader);
        }

        let received_crc = u16::from_be_bytes([bytes[14], bytes[15]]);
        let calculated_crc = crc16_ccitt(&bytes[..14]);

        if received_crc != calculated_crc {
            return Err(FramingError::HeaderCrcMismatch {
                expected: calculated_crc,
                received: received_crc,
            });
        }

        let major_version = bytes[0] >> 4;
        let minor_version = bytes[0] & 0x0F;

        let packet_type_value = bytes[1] & 0x0F;

        let packet_type = PacketType::from_wire(packet_type_value)
            .ok_or(FramingError::UnknownPacketType(packet_type_value))?;

        let session_id = u32::from_be_bytes([bytes[2], bytes[3], bytes[4], bytes[5]]);

        let sequence_number = u16::from_be_bytes([bytes[6], bytes[7]]);

        let flags = Flags::from_bits(bytes[8]);

        let fragment_index = bytes[9];
        let fragment_total = bytes[10];

        let payload_length = u16::from_be_bytes([bytes[11], bytes[12]]);

        let payload_type = bytes[13];

        Ok(Self {
            major_version,
            minor_version,
            packet_type,
            session_id,
            sequence_number,
            flags,
            fragment_index,
            fragment_total,
            payload_length,
            payload_type,
        })
    }
}

/// A complete VTP packet.
///
/// The packet contains the fixed header followed by the payload.
///
/// Payload CRC/FEC is intentionally not implemented here yet because
/// the FEC scheme is a separate pluggable L2 component.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packet {
    pub header: PacketHeader,
    pub payload: Vec<u8>,
}

impl Packet {
    /// Construct a packet and verify its payload length fits the header.
    pub fn new(header: PacketHeader, payload: Vec<u8>) -> Result<Self, FramingError> {
        if payload.len() > MAX_PAYLOAD_LENGTH {
            return Err(FramingError::PayloadTooLarge(payload.len()));
        }

        if payload.len() != header.payload_length as usize {
            return Err(FramingError::PayloadLengthMismatch {
                declared: header.payload_length,
                actual: payload.len(),
            });
        }

        Ok(Self { header, payload })
    }

    /// Encode the packet header followed by its payload.
    pub fn encode(&self) -> Vec<u8> {
        let mut output = Vec::with_capacity(HEADER_SIZE + self.payload.len());

        output.extend_from_slice(&self.header.encode());
        output.extend_from_slice(&self.payload);

        output
    }

    /// Decode a packet from bytes.
    ///
    /// The caller is expected to remove any L2 FEC/parity material before
    /// handing the frame to L3.
    pub fn decode(bytes: &[u8]) -> Result<Self, FramingError> {
        let header = PacketHeader::decode(bytes)?;

        let payload_start = HEADER_SIZE;
        let payload_end = payload_start + header.payload_length as usize;

        if bytes.len() < payload_end {
            return Err(FramingError::InsufficientPayload {
                declared: header.payload_length,
                available: bytes.len().saturating_sub(payload_start),
            });
        }

        if bytes.len() != payload_end {
            return Err(FramingError::TrailingBytes {
                expected: payload_end,
                actual: bytes.len(),
            });
        }

        let payload = bytes[payload_start..payload_end].to_vec();

        Self::new(header, payload)
    }
}

/// Errors produced by the VTP framing layer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FramingError {
    InsufficientHeader,

    HeaderCrcMismatch { expected: u16, received: u16 },

    UnknownPacketType(u8),

    PayloadTooLarge(usize),

    PayloadLengthMismatch { declared: u16, actual: usize },

    InsufficientPayload { declared: u16, available: usize },

    TrailingBytes { expected: usize, actual: usize },
}

impl fmt::Display for FramingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InsufficientHeader => write!(f, "insufficient bytes for VTP header"),
            Self::HeaderCrcMismatch { expected, received } => {
                write!(
                    f,
                    "header CRC mismatch: expected {expected:#06x}, received {received:#06x}"
                )
            }
            Self::UnknownPacketType(value) => {
                write!(f, "unknown VTP packet type: {value:#x}")
            }
            Self::PayloadTooLarge(size) => {
                write!(f, "payload too large: {size} bytes")
            }
            Self::PayloadLengthMismatch { declared, actual } => {
                write!(
                    f,
                    "payload length mismatch: header declares {declared}, actual is {actual}"
                )
            }
            Self::InsufficientPayload {
                declared,
                available,
            } => {
                write!(
                    f,
                    "insufficient payload: header declares {declared}, only {available} available"
                )
            }
            Self::TrailingBytes { expected, actual } => {
                write!(
                    f,
                    "unexpected trailing bytes: expected {expected}, received {actual}"
                )
            }
        }
    }
}

impl std::error::Error for FramingError {}

/// CRC-16-CCITT.
///
/// Polynomial: 0x1021
/// Initial value: 0xFFFF
///
/// Used for the v0.2 fixed header as required by RFC-0003 §2.
fn crc16_ccitt(data: &[u8]) -> u16 {
    let mut crc = 0xFFFFu16;

    for &byte in data {
        crc ^= (byte as u16) << 8;

        for _ in 0..8 {
            if crc & 0x8000 != 0 {
                crc = (crc << 1) ^ 0x1021;
            } else {
                crc <<= 1;
            }
        }
    }

    crc
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_header() -> PacketHeader {
        PacketHeader::new(
            PacketType::Data,
            0x1234_5678,
            0x1234,
            Flags::from_bits(Flags::TURN_YIELD),
            3,
            10,
            5,
            0x42,
        )
    }

    #[test]
    fn header_is_exactly_16_bytes() {
        let header = test_header();

        assert_eq!(header.encode().len(), HEADER_SIZE);
        assert_eq!(HEADER_SIZE, 16);
    }

    #[test]
    fn header_round_trip() {
        let original = test_header();
        let encoded = original.encode();

        let decoded = PacketHeader::decode(&encoded).unwrap();

        assert_eq!(decoded, original);
    }

    #[test]
    fn packet_round_trip() {
        let payload = b"hello".to_vec();

        let header = PacketHeader::new(
            PacketType::Data,
            0xDEAD_BEEF,
            42,
            Flags::default(),
            0,
            1,
            payload.len() as u16,
            0x01,
        );

        let packet = Packet::new(header, payload.clone()).unwrap();

        let encoded = packet.encode();
        let decoded = Packet::decode(&encoded).unwrap();

        assert_eq!(decoded.header, header);
        assert_eq!(decoded.payload, payload);
    }

    #[test]
    fn corrupted_header_is_rejected() {
        let header = test_header();
        let mut encoded = header.encode();

        encoded[6] ^= 0x01;

        let result = PacketHeader::decode(&encoded);

        assert!(matches!(
            result,
            Err(FramingError::HeaderCrcMismatch { .. })
        ));
    }

    #[test]
    fn corrupted_crc_is_rejected() {
        let header = test_header();
        let mut encoded = header.encode();

        encoded[15] ^= 0xFF;

        let result = PacketHeader::decode(&encoded);

        assert!(matches!(
            result,
            Err(FramingError::HeaderCrcMismatch { .. })
        ));
    }

    #[test]
    fn payload_type_is_opaque() {
        let header = PacketHeader::new(PacketType::Data, 1, 1, Flags::default(), 0, 1, 0, 0xFE);

        let encoded = header.encode();
        let decoded = PacketHeader::decode(&encoded).unwrap();

        assert_eq!(decoded.payload_type, 0xFE);
    }

    #[test]
    fn all_defined_packet_types_round_trip() {
        let packet_types = [
            PacketType::Sync,
            PacketType::SessionInit,
            PacketType::SessionAck,
            PacketType::Caps,
            PacketType::CapsAck,
            PacketType::Data,
            PacketType::Ack,
            PacketType::Nack,
            PacketType::Keepalive,
            PacketType::Fin,
            PacketType::FinAck,
            PacketType::Rst,
        ];

        for packet_type in packet_types {
            let header = PacketHeader::new(packet_type, 123, 456, Flags::default(), 0, 1, 0, 0);

            let decoded = PacketHeader::decode(&header.encode()).unwrap();

            assert_eq!(decoded.packet_type, packet_type);
        }
    }

    #[test]
    fn packet_length_mismatch_is_rejected() {
        let header = PacketHeader::new(PacketType::Data, 1, 1, Flags::default(), 0, 1, 10, 0);

        let result = Packet::new(header, vec![1, 2, 3]);

        assert!(matches!(
            result,
            Err(FramingError::PayloadLengthMismatch {
                declared: 10,
                actual: 3
            })
        ));
    }

    #[test]
    fn truncated_header_is_rejected() {
        let result = PacketHeader::decode(&[0u8; 15]);

        assert_eq!(result, Err(FramingError::InsufficientHeader));
    }

    #[test]
    fn truncated_payload_is_rejected() {
        let header = PacketHeader::new(PacketType::Data, 1, 1, Flags::default(), 0, 1, 5, 0);

        let mut encoded = header.encode().to_vec();
        encoded.extend_from_slice(&[1, 2]);

        let result = Packet::decode(&encoded);

        assert!(matches!(
            result,
            Err(FramingError::InsufficientPayload {
                declared: 5,
                available: 2
            })
        ));
    }
}
