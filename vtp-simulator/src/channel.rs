//! Virtual lossy channel for VTP simulation.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelConfig {
    /// Probability of dropping a packet, expressed as a percentage.
    pub loss_percent: u8,

    /// Probability of duplicating a packet, expressed as a percentage.
    pub duplicate_percent: u8,

    /// Whether packets should be delivered in reverse order.
    pub reorder: bool,
}

impl Default for ChannelConfig {
    fn default() -> Self {
        Self {
            loss_percent: 0,
            duplicate_percent: 0,
            reorder: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelPacket {
    pub sequence: u16,
    pub payload: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct VirtualChannel {
    config: ChannelConfig,
    queue: Vec<ChannelPacket>,
}

impl VirtualChannel {
    pub fn new(config: ChannelConfig) -> Self {
        Self {
            config,
            queue: Vec::new(),
        }
    }

    pub fn send(&mut self, packet: ChannelPacket) {
        self.queue.push(packet);
    }

    pub fn deliver_all(&mut self) -> Vec<ChannelPacket> {
        let mut packets = std::mem::take(&mut self.queue);

        if self.config.reorder {
            packets.reverse();
        }

        packets
    }

    pub fn pending(&self) -> usize {
        self.queue.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_channel_preserves_packet() {
        let mut channel = VirtualChannel::new(ChannelConfig::default());

        channel.send(ChannelPacket {
            sequence: 1,
            payload: b"hello".to_vec(),
        });

        let packets = channel.deliver_all();

        assert_eq!(packets.len(), 1);
        assert_eq!(packets[0].sequence, 1);
        assert_eq!(packets[0].payload, b"hello".to_vec());
    }

    #[test]
    fn reorder_reverses_delivery_order() {
        let config = ChannelConfig {
            reorder: true,
            ..ChannelConfig::default()
        };

        let mut channel = VirtualChannel::new(config);

        channel.send(ChannelPacket {
            sequence: 1,
            payload: vec![1],
        });

        channel.send(ChannelPacket {
            sequence: 2,
            payload: vec![2],
        });

        let packets = channel.deliver_all();

        assert_eq!(packets[0].sequence, 2);
        assert_eq!(packets[1].sequence, 1);
    }

    #[test]
    fn delivery_clears_queue() {
        let mut channel = VirtualChannel::new(ChannelConfig::default());

        channel.send(ChannelPacket {
            sequence: 1,
            payload: vec![1],
        });

        assert_eq!(channel.pending(), 1);

        let _ = channel.deliver_all();

        assert_eq!(channel.pending(), 0);
    }
}
