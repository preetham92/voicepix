use super::*;

#[test]
fn sequence_space_has_large_safety_margin() {
    assert_eq!(SEQUENCE_SPACE, 65_536);
    assert!(SEQUENCE_SPACE_IS_SAFE);
}

#[test]
fn sender_assigns_sequential_numbers() {
    let mut sender = ReliabilitySender::new(SequenceNumber::new(100));

    assert_eq!(
        sender.send(b"one".to_vec()),
        SendResult::Sent(SequenceNumber::new(100))
    );

    assert_eq!(
        sender.send(b"two".to_vec()),
        SendResult::Sent(SequenceNumber::new(101))
    );
}

#[test]
fn sender_respects_window_limit() {
    let mut sender = ReliabilitySender::with_window(SequenceNumber::new(0), 2);

    assert!(matches!(sender.send(vec![1]), SendResult::Sent(_)));
    assert!(matches!(sender.send(vec![2]), SendResult::Sent(_)));

    assert_eq!(sender.send(vec![3]), SendResult::WindowFull);
}

#[test]
fn sender_ack_releases_window() {
    let mut sender = ReliabilitySender::with_window(SequenceNumber::new(10), 2);

    sender.send(vec![1]);
    sender.send(vec![2]);

    let result = sender.acknowledge(SequenceNumber::new(10));

    assert!(matches!(result, AckResult::Advanced { removed: 1, .. }));

    assert_eq!(sender.outstanding_count(), 1);

    assert!(matches!(sender.send(vec![3]), SendResult::Sent(_)));
}

#[test]
fn sender_timeout_backoffs() {
    let mut sender = ReliabilitySender::new(SequenceNumber::new(7));

    sender.send(b"payload".to_vec());

    let result = sender.timeout(SequenceNumber::new(7));

    match result {
        TimeoutResult::Retransmit(packet) => {
            assert_eq!(packet.sequence, SequenceNumber::new(7));
            assert_eq!(packet.attempts, 2);
            assert_eq!(packet.rto_ms, 1_000);
        }
        other => panic!("unexpected result: {other:?}"),
    }
}

#[test]
fn receiver_delivers_in_order_packet() {
    let mut receiver = ReliabilityReceiver::new(SequenceNumber::new(10));

    let result = receiver.receive(SequenceNumber::new(10), b"hello".to_vec());

    assert_eq!(
        result,
        ReceiveResult::Delivered {
            sequence: SequenceNumber::new(10),
            payload: b"hello".to_vec(),
        }
    );

    assert_eq!(receiver.next_expected(), SequenceNumber::new(11));
    assert_eq!(receiver.pending_delivery_count(), 0);
}

#[test]
fn receiver_buffers_future_packet() {
    let mut receiver = ReliabilityReceiver::new(SequenceNumber::new(10));

    let result = receiver.receive(SequenceNumber::new(12), b"future".to_vec());

    assert_eq!(
        result,
        ReceiveResult::Buffered {
            sequence: SequenceNumber::new(12)
        }
    );

    assert_eq!(receiver.buffered_count(), 1);
    assert_eq!(receiver.next_expected(), SequenceNumber::new(10));
}

#[test]
fn receiver_detects_duplicate() {
    let mut receiver = ReliabilityReceiver::new(SequenceNumber::new(10));

    receiver.receive(SequenceNumber::new(10), b"hello".to_vec());

    let result = receiver.receive(SequenceNumber::new(10), b"hello".to_vec());

    assert_eq!(
        result,
        ReceiveResult::Duplicate {
            sequence: SequenceNumber::new(10)
        }
    );
}

#[test]
fn receiver_rejects_packet_outside_window() {
    let mut receiver = ReliabilityReceiver::with_window(SequenceNumber::new(10), 4);

    let result = receiver.receive(SequenceNumber::new(20), vec![1]);

    assert_eq!(
        result,
        ReceiveResult::Rejected {
            sequence: SequenceNumber::new(20)
        }
    );
}

#[test]
fn receiver_ack_tracks_last_delivered_packet() {
    let mut receiver = ReliabilityReceiver::new(SequenceNumber::new(50));

    receiver.receive(SequenceNumber::new(50), vec![1]);

    assert_eq!(receiver.ack(), AckDecision::Ack(SequenceNumber::new(50)));
}

#[test]
fn sequence_wraparound_works_in_receiver() {
    let mut receiver = ReliabilityReceiver::new(SequenceNumber::new(u16::MAX));

    let result = receiver.receive(SequenceNumber::new(u16::MAX), vec![1]);

    assert!(matches!(result, ReceiveResult::Delivered { .. }));

    assert_eq!(receiver.next_expected(), SequenceNumber::new(0));
}

#[test]
fn receiver_preserves_buffered_payloads_when_gap_is_filled() {
    let mut receiver = ReliabilityReceiver::new(SequenceNumber::new(9));

    let result_10 = receiver.receive(SequenceNumber::new(10), b"ten".to_vec());

    assert_eq!(
        result_10,
        ReceiveResult::Buffered {
            sequence: SequenceNumber::new(10)
        }
    );

    let result_11 = receiver.receive(SequenceNumber::new(11), b"eleven".to_vec());

    assert_eq!(
        result_11,
        ReceiveResult::Buffered {
            sequence: SequenceNumber::new(11)
        }
    );

    assert_eq!(receiver.buffered_count(), 2);

    let result_9 = receiver.receive(SequenceNumber::new(9), b"nine".to_vec());

    assert_eq!(
        result_9,
        ReceiveResult::Delivered {
            sequence: SequenceNumber::new(9),
            payload: b"nine".to_vec(),
        }
    );

    assert_eq!(receiver.next_expected(), SequenceNumber::new(12));
    assert_eq!(receiver.buffered_count(), 0);

    assert_eq!(
        receiver.take_delivered(),
        Some((SequenceNumber::new(10), b"ten".to_vec()))
    );

    assert_eq!(
        receiver.take_delivered(),
        Some((SequenceNumber::new(11), b"eleven".to_vec()))
    );

    assert_eq!(receiver.take_delivered(), None);
}

#[test]
fn receiver_preserves_multiple_buffered_payloads_in_order() {
    let mut receiver = ReliabilityReceiver::new(SequenceNumber::new(10));

    receiver.receive(SequenceNumber::new(13), b"thirteen".to_vec());
    receiver.receive(SequenceNumber::new(11), b"eleven".to_vec());
    receiver.receive(SequenceNumber::new(12), b"twelve".to_vec());

    assert_eq!(receiver.buffered_count(), 3);

    let result = receiver.receive(SequenceNumber::new(10), b"ten".to_vec());

    assert_eq!(
        result,
        ReceiveResult::Delivered {
            sequence: SequenceNumber::new(10),
            payload: b"ten".to_vec(),
        }
    );

    assert_eq!(receiver.next_expected(), SequenceNumber::new(14));

    let delivered = receiver.take_all_delivered();

    assert_eq!(
        delivered,
        vec![
            (SequenceNumber::new(11), b"eleven".to_vec()),
            (SequenceNumber::new(12), b"twelve".to_vec()),
            (SequenceNumber::new(13), b"thirteen".to_vec()),
        ]
    );
}

#[test]
fn receiver_pending_delivery_count_tracks_drained_packets() {
    let mut receiver = ReliabilityReceiver::new(SequenceNumber::new(1));

    receiver.receive(SequenceNumber::new(2), b"two".to_vec());
    receiver.receive(SequenceNumber::new(3), b"three".to_vec());

    assert_eq!(receiver.pending_delivery_count(), 0);

    receiver.receive(SequenceNumber::new(1), b"one".to_vec());

    assert_eq!(receiver.pending_delivery_count(), 2);

    assert_eq!(
        receiver.take_delivered(),
        Some((SequenceNumber::new(2), b"two".to_vec()))
    );

    assert_eq!(receiver.pending_delivery_count(), 1);

    assert_eq!(
        receiver.take_delivered(),
        Some((SequenceNumber::new(3), b"three".to_vec()))
    );

    assert_eq!(receiver.pending_delivery_count(), 0);
}

#[test]
fn receiver_does_not_duplicate_buffered_delivery() {
    let mut receiver = ReliabilityReceiver::new(SequenceNumber::new(10));

    receiver.receive(SequenceNumber::new(11), b"eleven".to_vec());

    let first = receiver.receive(SequenceNumber::new(10), b"ten".to_vec());

    assert!(matches!(first, ReceiveResult::Delivered { .. }));

    assert_eq!(
        receiver.take_delivered(),
        Some((SequenceNumber::new(11), b"eleven".to_vec()))
    );

    assert_eq!(receiver.take_delivered(), None);

    let duplicate = receiver.receive(SequenceNumber::new(11), b"eleven".to_vec());

    assert_eq!(
        duplicate,
        ReceiveResult::Duplicate {
            sequence: SequenceNumber::new(11)
        }
    );
}

#[test]
fn sender_acknowledgement_handles_sequence_wraparound() {
    let mut sender = ReliabilitySender::with_window(SequenceNumber::new(u16::MAX - 1), 4);

    sender.send(b"65534".to_vec());
    sender.send(b"65535".to_vec());
    sender.send(b"0".to_vec());
    sender.send(b"1".to_vec());

    let result = sender.acknowledge(SequenceNumber::new(0));

    assert_eq!(
        result,
        AckResult::Advanced {
            acknowledged: SequenceNumber::new(0),
            removed: 3,
        }
    );

    assert_eq!(sender.outstanding_count(), 1);

    assert!(sender.outstanding(SequenceNumber::new(1)).is_some());
}
