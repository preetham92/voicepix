//! VTP reliability layer.
//!
//! Implements the bounded sequence-number and delivery machinery required
//! by RFC-0004.
//!
//! This layer deliberately does not construct raw wire packets.
//! Framing and session management remain separate concerns.

pub mod receiver;
pub mod sender;
pub mod sequence;

pub use receiver::{AckDecision, ReceiveResult, ReliabilityReceiver};
pub use sender::{AckResult, OutstandingPacket, ReliabilitySender, SendResult, TimeoutResult};
pub use sequence::{
    MAX_LOSS_AMBIGUITY, MAX_WINDOW_SIZE, SEQUENCE_SPACE, SEQUENCE_SPACE_IS_SAFE, SequenceNumber,
};

#[cfg(test)]
mod tests;
