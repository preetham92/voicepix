//! Events consumed by the VTP session state machine.
//!
//! The session layer operates on semantic events rather than directly
//! manipulating raw wire bytes.

use crate::framing::PacketType;

/// Events that can cause a VTP session state transition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionEvent {
    /// Local application requests a new transfer.
    StartTransfer,

    /// A valid SYNC packet was received.
    ReceivedSync,

    /// A valid SESSION_INIT packet was received.
    ///
    /// The nonce is the peer's handshake nonce.
    ReceivedSessionInit { nonce: u64 },

    /// A valid SESSION_ACK packet was received.
    ReceivedSessionAck,

    /// A valid CAPS packet was received.
    ReceivedCaps,

    /// A valid CAPS_ACK packet was received.
    ReceivedCapsAck,

    /// A DATA packet was received.
    ReceivedData,

    /// A valid ACK packet was received.
    ReceivedAck,

    /// A valid NACK packet was received.
    ReceivedNack,

    /// A FIN packet was received.
    ReceivedFin,

    /// A valid FIN_ACK packet was received.
    ReceivedFinAck,

    /// A RST packet was received.
    ReceivedRst,

    /// A keepalive packet was received.
    ReceivedKeepalive,

    /// A retransmission/session timer expired.
    Timeout,

    /// The local application requests termination.
    Close,

    /// An invalid packet was received for the current state.
    InvalidPacket(PacketType),
}
