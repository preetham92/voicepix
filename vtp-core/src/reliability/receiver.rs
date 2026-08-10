//! VTP reliability receiver.
//!
//! Handles in-order delivery, duplicate detection and bounded
//! out-of-order buffering.
//!
//! When an in-order packet closes a gap, all newly contiguous buffered
//! packets are preserved in the delivery queue instead of being discarded.

use std::collections::{BTreeMap, VecDeque};

use super::sequence::{MAX_WINDOW_SIZE, SequenceNumber};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReceiveResult {
    /// Packet is exactly the next expected packet.
    Delivered {
        sequence: SequenceNumber,
        payload: Vec<u8>,
    },

    /// Packet arrived ahead of the expected sequence.
    Buffered { sequence: SequenceNumber },

    /// Packet was already delivered.
    Duplicate { sequence: SequenceNumber },

    /// Packet is outside the acceptable receive window.
    Rejected { sequence: SequenceNumber },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AckDecision {
    Ack(SequenceNumber),
    Nack(SequenceNumber),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReliabilityReceiver {
    next_expected: SequenceNumber,
    window_size: u16,

    /// Out-of-order packets waiting for a missing predecessor.
    buffered: BTreeMap<u16, Vec<u8>>,

    /// Recently delivered sequence numbers.
    ///
    /// This allows retransmitted packets to be classified as
    /// `Duplicate` instead of being mistaken for packets that are
    /// outside the forward receive window.
    recent_delivered: VecDeque<u16>,

    /// Packets that became deliverable while draining the reorder buffer.
    ///
    /// The packet returned directly from `receive()` is not placed here.
    /// Any additional packets released by filling a gap are queued here
    /// in sequence order and can be retrieved using `take_delivered()`.
    delivered: VecDeque<(SequenceNumber, Vec<u8>)>,
}

impl ReliabilityReceiver {
    /// Create a receiver using the maximum configured receive window.
    pub fn new(initial_sequence: SequenceNumber) -> Self {
        Self::with_window(initial_sequence, MAX_WINDOW_SIZE)
    }

    /// Create a receiver with an explicit receive window.
    pub fn with_window(initial_sequence: SequenceNumber, window_size: u16) -> Self {
        assert!(
            window_size > 0 && window_size <= MAX_WINDOW_SIZE,
            "window size must be between 1 and MAX_WINDOW_SIZE"
        );

        Self {
            next_expected: initial_sequence,
            window_size,
            buffered: BTreeMap::new(),
            recent_delivered: VecDeque::with_capacity(window_size as usize),
            delivered: VecDeque::new(),
        }
    }

    /// Return the next sequence number expected by the receiver.
    pub const fn next_expected(&self) -> SequenceNumber {
        self.next_expected
    }

    /// Return the configured receive window size.
    pub const fn window_size(&self) -> u16 {
        self.window_size
    }

    /// Return the number of currently buffered out-of-order packets.
    pub fn buffered_count(&self) -> usize {
        self.buffered.len()
    }

    /// Return the number of additional packets waiting to be delivered.
    pub fn pending_delivery_count(&self) -> usize {
        self.delivered.len()
    }

    /// Process one received data payload.
    ///
    /// If this packet fills a gap, the packet itself is returned as
    /// `Delivered`. Any additional buffered packets that become
    /// contiguous are preserved and can be retrieved with
    /// `take_delivered()`.
    pub fn receive(&mut self, sequence: SequenceNumber, payload: Vec<u8>) -> ReceiveResult {
        // -------------------------------------------------------------
        // Duplicate detection
        // -------------------------------------------------------------
        //
        // Check recently delivered packets before performing the
        // forward-window calculation.
        //
        // This is important when `sequence` is immediately behind
        // `next_expected`. For example:
        //
        //   delivered:     10
        //   next_expected: 11
        //   retransmit:    10
        //
        // A modulo forward-distance calculation would produce 65535,
        // which would incorrectly look like an out-of-window packet.
        if self.is_recently_delivered(sequence) {
            return ReceiveResult::Duplicate { sequence };
        }

        // -------------------------------------------------------------
        // Expected packet
        // -------------------------------------------------------------
        if sequence.same(self.next_expected) {
            let result = ReceiveResult::Delivered { sequence, payload };

            self.record_delivered(sequence);
            self.next_expected = self.next_expected.next();

            self.drain_contiguous();

            return result;
        }

        // -------------------------------------------------------------
        // Forward receive window
        // -------------------------------------------------------------
        let distance = self.next_expected.forward_distance(sequence);

        if distance <= self.window_size {
            if self.buffered.contains_key(&sequence.value()) {
                return ReceiveResult::Duplicate { sequence };
            }

            self.buffered.insert(sequence.value(), payload);

            ReceiveResult::Buffered { sequence }
        } else {
            ReceiveResult::Rejected { sequence }
        }
    }

    /// Retrieve the next packet that became deliverable while closing
    /// a previously missing sequence gap.
    ///
    /// Returns `None` when there are no additional packets waiting.
    pub fn take_delivered(&mut self) -> Option<(SequenceNumber, Vec<u8>)> {
        self.delivered.pop_front()
    }

    /// Drain all currently pending deliveries.
    ///
    /// Packets are returned in sequence order.
    pub fn take_all_delivered(&mut self) -> Vec<(SequenceNumber, Vec<u8>)> {
        self.delivered.drain(..).collect()
    }

    /// Return the ACK that should be sent for the current receive state.
    pub const fn ack(&self) -> AckDecision {
        AckDecision::Ack(self.next_expected.previous())
    }

    /// Return the earliest missing sequence if there is a buffered packet
    /// beyond a gap.
    pub fn nack(&self) -> Option<SequenceNumber> {
        if self.buffered.is_empty() {
            None
        } else {
            Some(self.next_expected)
        }
    }

    /// Check whether a sequence number was recently delivered.
    fn is_recently_delivered(&self, sequence: SequenceNumber) -> bool {
        self.recent_delivered
            .iter()
            .any(|&value| value == sequence.value())
    }

    /// Record a successfully delivered sequence number.
    ///
    /// The history is bounded by the receive window size so memory usage
    /// remains constant with respect to the lifetime of the receiver.
    fn record_delivered(&mut self, sequence: SequenceNumber) {
        let value = sequence.value();

        if self.recent_delivered.len() >= self.window_size as usize {
            self.recent_delivered.pop_front();
        }

        self.recent_delivered.push_back(value);
    }

    /// Remove contiguous packets following the newly delivered packet.
    ///
    /// IMPORTANT:
    /// The payloads are preserved in `self.delivered`.
    /// They must never be silently discarded.
    fn drain_contiguous(&mut self) {
        loop {
            let sequence = self.next_expected;

            match self.buffered.remove(&sequence.value()) {
                Some(payload) => {
                    self.record_delivered(sequence);

                    self.delivered.push_back((sequence, payload));

                    self.next_expected = self.next_expected.next();
                }

                None => break,
            }
        }
    }
}
