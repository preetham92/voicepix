//! VTP sequence-number arithmetic.
//!
//! Reliability uses a 16-bit sequence-number space.
//!
//! RFC-0004 establishes the safety requirement:
//!
//! `S > W_max + L_max`
//!
//! where:
//! - `S` = sequence-number space
//! - `W_max` = maximum active reliability window
//! - `L_max` = maximum outstanding loss/reordering ambiguity
//!
//! VTP uses the full u16 sequence space (65536 values), leaving a very
//! large safety margin over the protocol's bounded windows.

/// Number of values in the VTP sequence-number space.
pub const SEQUENCE_SPACE: u32 = 1 << 16;

/// Maximum sender/receiver reliability window for this implementation.
///
/// This is deliberately bounded well below the sequence-number space.
pub const MAX_WINDOW_SIZE: u16 = 32;

/// Maximum number of sequence positions that may remain ambiguous because
/// of loss/reordering in the reliability model.
pub const MAX_LOSS_AMBIGUITY: u16 = 16;

/// The RFC-0004 sequence-space safety condition.
///
/// `S > W_MAX + L_MAX`
///
/// Numerically:
///
/// `65536 > 32 + 16`
pub const SEQUENCE_SPACE_IS_SAFE: bool =
    SEQUENCE_SPACE > (MAX_WINDOW_SIZE as u32 + MAX_LOSS_AMBIGUITY as u32);

/// A VTP 16-bit sequence number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SequenceNumber(u16);

impl SequenceNumber {
    /// Create a sequence number from its wire representation.
    pub const fn new(value: u16) -> Self {
        Self(value)
    }

    /// Return the wire representation.
    pub const fn value(self) -> u16 {
        self.0
    }

    /// Return the next sequence number with modulo-2^16 wrapping.
    pub const fn next(self) -> Self {
        Self(self.0.wrapping_add(1))
    }

    /// Return the previous sequence number with modulo-2^16 wrapping.
    pub const fn previous(self) -> Self {
        Self(self.0.wrapping_sub(1))
    }

    /// Add a bounded forward offset.
    pub const fn wrapping_add(self, offset: u16) -> Self {
        Self(self.0.wrapping_add(offset))
    }

    /// Calculate the forward distance from `self` to `other`.
    ///
    /// This is modulo 2^16 and is intended for comparisons inside a
    /// bounded reliability window.
    pub const fn forward_distance(self, other: Self) -> u16 {
        other.0.wrapping_sub(self.0)
    }

    /// Determine whether `other` is ahead of `self` within a bounded
    /// forward window.
    pub const fn is_ahead_of(self, other: Self, window: u16) -> bool {
        let distance = self.forward_distance(other);

        distance != 0 && distance <= window
    }

    /// Determine whether `other` is exactly the same sequence number.
    pub const fn same(self, other: Self) -> bool {
        self.0 == other.0
    }
}

impl From<u16> for SequenceNumber {
    fn from(value: u16) -> Self {
        Self::new(value)
    }
}

impl From<SequenceNumber> for u16 {
    fn from(value: SequenceNumber) -> Self {
        value.value()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sequence_space_is_safe() {
        assert!(SEQUENCE_SPACE_IS_SAFE);
        assert!(SEQUENCE_SPACE > 48);
    }

    #[test]
    fn sequence_wraps_forward() {
        let sequence = SequenceNumber::new(u16::MAX);

        assert_eq!(sequence.next(), SequenceNumber::new(0));
    }

    #[test]
    fn sequence_wraps_backward() {
        let sequence = SequenceNumber::new(0);

        assert_eq!(sequence.previous(), SequenceNumber::new(u16::MAX));
    }

    #[test]
    fn forward_distance_is_modulo_two_to_sixteen() {
        let a = SequenceNumber::new(u16::MAX);
        let b = SequenceNumber::new(0);

        assert_eq!(a.forward_distance(b), 1);
    }

    #[test]
    fn bounded_forward_comparison_works() {
        let base = SequenceNumber::new(100);

        assert!(base.is_ahead_of(SequenceNumber::new(101), 32));
        assert!(base.is_ahead_of(SequenceNumber::new(132), 32));
        assert!(!base.is_ahead_of(SequenceNumber::new(133), 32));
    }

    #[test]
    fn equality_is_explicit() {
        let a = SequenceNumber::new(42);
        let b = SequenceNumber::new(42);

        assert!(a.same(b));
    }
}
