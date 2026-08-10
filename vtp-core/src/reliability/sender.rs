//! VTP reliability sender.

use std::collections::BTreeMap;

use super::sequence::{MAX_WINDOW_SIZE, SequenceNumber};

pub const DEFAULT_MAX_RETRIES: u8 = 5;
pub const DEFAULT_RTO_MS: u32 = 500;
pub const DEFAULT_MAX_RTO_MS: u32 = 8_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutstandingPacket {
    pub sequence: SequenceNumber,
    pub payload: Vec<u8>,
    pub attempts: u8,
    pub rto_ms: u32,
}

impl OutstandingPacket {
    pub fn new(sequence: SequenceNumber, payload: Vec<u8>) -> Self {
        Self {
            sequence,
            payload,
            attempts: 1,
            rto_ms: DEFAULT_RTO_MS,
        }
    }

    pub fn backoff(&mut self) {
        self.attempts = self.attempts.saturating_add(1);
        self.rto_ms = self.rto_ms.saturating_mul(2).min(DEFAULT_MAX_RTO_MS);
    }

    pub const fn retry_exhausted(&self) -> bool {
        self.attempts > DEFAULT_MAX_RETRIES
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendResult {
    Sent(SequenceNumber),
    WindowFull,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AckResult {
    Advanced {
        acknowledged: SequenceNumber,
        removed: usize,
    },
    DuplicateOrStale,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimeoutResult {
    Retransmit(OutstandingPacket),
    Failed(SequenceNumber),
    NothingToDo,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReliabilitySender {
    next_sequence: SequenceNumber,
    oldest_sequence: Option<SequenceNumber>,
    window_size: u16,
    outstanding: BTreeMap<u16, OutstandingPacket>,
    failed: bool,
}

impl ReliabilitySender {
    pub fn new(initial_sequence: SequenceNumber) -> Self {
        Self::with_window(initial_sequence, MAX_WINDOW_SIZE)
    }

    pub fn with_window(initial_sequence: SequenceNumber, window_size: u16) -> Self {
        assert!(
            window_size > 0 && window_size <= MAX_WINDOW_SIZE,
            "window size must be between 1 and MAX_WINDOW_SIZE"
        );

        Self {
            next_sequence: initial_sequence,
            window_size,
            outstanding: BTreeMap::new(),
            oldest_sequence: None,
            failed: false,
        }
    }

    pub const fn next_sequence(&self) -> SequenceNumber {
        self.next_sequence
    }

    pub const fn window_size(&self) -> u16 {
        self.window_size
    }

    pub fn outstanding_count(&self) -> usize {
        self.outstanding.len()
    }

    pub const fn is_failed(&self) -> bool {
        self.failed
    }

    pub fn is_window_full(&self) -> bool {
        self.outstanding.len() >= self.window_size as usize
    }

    pub fn send(&mut self, payload: Vec<u8>) -> SendResult {
        if self.failed {
            return SendResult::Failed;
        }

        if self.is_window_full() {
            return SendResult::WindowFull;
        }

        let sequence = self.next_sequence;

        self.outstanding
            .insert(sequence.value(), OutstandingPacket::new(sequence, payload));

        if self.oldest_sequence.is_none() {
            self.oldest_sequence = Some(sequence);
        }

        self.next_sequence = self.next_sequence.next();

        SendResult::Sent(sequence)
    }

    /// Process a cumulative ACK.
    ///
    /// A sequence is acknowledged when it lies in the forward interval
    /// from the oldest outstanding sequence through the ACK sequence.
    pub fn acknowledge(&mut self, acknowledged: SequenceNumber) -> AckResult {
        if self.failed {
            return AckResult::Failed;
        }

        if self.outstanding.is_empty() {
            return AckResult::DuplicateOrStale;
        }

        let oldest = self
            .oldest_sequence
            .expect("outstanding map cannot be empty");

        let distance_to_ack = oldest.forward_distance(acknowledged);

        if distance_to_ack >= self.window_size {
            return AckResult::DuplicateOrStale;
        }

        let keys: Vec<u16> = self
            .outstanding
            .values()
            .filter(|packet| oldest.forward_distance(packet.sequence) <= distance_to_ack)
            .map(|packet| packet.sequence.value())
            .collect();

        let removed = keys
            .into_iter()
            .filter(|key| self.outstanding.remove(key).is_some())
            .count();

        if self.outstanding.is_empty() {
            self.oldest_sequence = None;
        } else {
            self.oldest_sequence = Some(acknowledged.next());
        }

        if removed == 0 {
            AckResult::DuplicateOrStale
        } else {
            AckResult::Advanced {
                acknowledged,
                removed,
            }
        }
    }

    pub fn timeout(&mut self, sequence: SequenceNumber) -> TimeoutResult {
        if self.failed {
            return TimeoutResult::NothingToDo;
        }

        let Some(packet) = self.outstanding.get_mut(&sequence.value()) else {
            return TimeoutResult::NothingToDo;
        };

        packet.backoff();

        if packet.retry_exhausted() {
            self.failed = true;
            return TimeoutResult::Failed(sequence);
        }

        TimeoutResult::Retransmit(packet.clone())
    }

    pub fn fail(&mut self) {
        self.failed = true;
    }

    pub fn outstanding(&self, sequence: SequenceNumber) -> Option<&OutstandingPacket> {
        self.outstanding.get(&sequence.value())
    }
}
