mod channel;

use vtp_core::framing::{Packet, PacketHeader, PacketType};
use vtp_core::reliability::{ReliabilityReceiver, ReliabilitySender, SendResult, SequenceNumber};
use vtp_core::session::{SessionEvent, SessionMachine, SessionRole, SessionState};

fn main() {
    println!("=== VoicePix VTP Simulator ===");
    println!();

    // ---------------------------------------------------------------
    // 1. Create initiator and responder session machines
    // ---------------------------------------------------------------

    let mut initiator = SessionMachine::new(SessionRole::Initiator, 100, 1);
    let mut responder = SessionMachine::new(SessionRole::Responder, 200, 2);

    println!("1. Session initialization");
    println!("   Initiator: {:?}", initiator.state());
    println!("   Responder: {:?}", responder.state());
    println!();

    // ---------------------------------------------------------------
    // 2. Initiator starts a transfer
    // ---------------------------------------------------------------

    let transition = initiator.handle_event(SessionEvent::StartTransfer);

    println!("2. Initiator starts transfer");
    println!("   {:?} -> {:?}", transition.previous, transition.current);
    println!("   Actions: {:?}", transition.actions);
    println!();

    assert_eq!(initiator.state(), SessionState::SyncTx);

    // ---------------------------------------------------------------
    // 3. Simulate SYNC reaching responder
    // ---------------------------------------------------------------

    let transition = responder.handle_event(SessionEvent::ReceivedSync);

    println!("3. Responder receives SYNC");
    println!("   {:?} -> {:?}", transition.previous, transition.current);
    println!("   Actions: {:?}", transition.actions);
    println!();

    assert_eq!(responder.state(), SessionState::SyncDetected);

    // ---------------------------------------------------------------
    // 4. Initiator sends SESSION_INIT
    // ---------------------------------------------------------------

    let transition = initiator.handle_event(SessionEvent::Timeout);

    println!("4. Initiator sends SESSION_INIT");
    println!("   {:?} -> {:?}", transition.previous, transition.current);
    println!("   Actions: {:?}", transition.actions);
    println!();

    assert_eq!(initiator.state(), SessionState::HandshakeWait);

    // ---------------------------------------------------------------
    // 5. Responder receives SESSION_INIT
    // ---------------------------------------------------------------

    let transition = responder.handle_event(SessionEvent::ReceivedSessionInit { nonce: 100 });

    println!("5. Responder receives SESSION_INIT");
    println!("   {:?} -> {:?}", transition.previous, transition.current);
    println!("   Actions: {:?}", transition.actions);
    println!();

    assert_eq!(responder.state(), SessionState::HandshakeRespond);

    // ---------------------------------------------------------------
    // 6. Initiator receives SESSION_ACK
    // ---------------------------------------------------------------

    let transition = initiator.handle_event(SessionEvent::ReceivedSessionAck);

    println!("6. Initiator receives SESSION_ACK");
    println!("   {:?} -> {:?}", transition.previous, transition.current);
    println!("   Actions: {:?}", transition.actions);
    println!();

    assert_eq!(initiator.state(), SessionState::Negotiating);

    // ---------------------------------------------------------------
    // 7. Capability negotiation
    // ---------------------------------------------------------------

    let transition = responder.handle_event(SessionEvent::ReceivedCaps);

    println!("7. Responder receives CAPS");
    println!("   {:?} -> {:?}", transition.previous, transition.current);
    println!("   Actions: {:?}", transition.actions);
    println!();

    assert_eq!(responder.state(), SessionState::NegotiatingRespond);

    let transition = initiator.handle_event(SessionEvent::ReceivedCapsAck);

    println!("8. Initiator receives CAPS_ACK");
    println!("   {:?} -> {:?}", transition.previous, transition.current);
    println!("   Actions: {:?}", transition.actions);
    println!();

    assert_eq!(initiator.state(), SessionState::TransferActive);

    let transition = responder.handle_event(SessionEvent::ReceivedCapsAck);

    println!("9. Responder receives CAPS_ACK");
    println!("   {:?} -> {:?}", transition.previous, transition.current);
    println!("   Actions: {:?}", transition.actions);
    println!();

    assert_eq!(responder.state(), SessionState::TransferActive);

    println!("Session established successfully.");
    println!();

    // ---------------------------------------------------------------
    // 10. Create reliability sender and receiver
    // ---------------------------------------------------------------

    let mut sender = ReliabilitySender::new(SequenceNumber::new(0));
    let mut receiver = ReliabilityReceiver::new(SequenceNumber::new(0));

    println!("10. Reliability layer initialized");
    println!("    Sender next sequence: {:?}", sender.next_sequence());
    println!("    Receiver next expected: {:?}", receiver.next_expected());
    println!();

    // ---------------------------------------------------------------
    // 11. Send payloads
    // ---------------------------------------------------------------

    let payloads = [
        b"Hello ".to_vec(),
        b"from ".to_vec(),
        b"VoicePix ".to_vec(),
        b"VTP!".to_vec(),
    ];

    println!("11. Sending payloads");

    let mut sequences = Vec::new();

    for payload in payloads {
        match sender.send(payload.clone()) {
            SendResult::Sent(sequence) => {
                println!(
                    "    Sent sequence {:?}: {:?}",
                    sequence,
                    String::from_utf8_lossy(&payload)
                );

                sequences.push((sequence, payload));
            }

            other => {
                panic!("unexpected send result: {other:?}");
            }
        }
    }

    println!();

    // ---------------------------------------------------------------
    // 12. Simulate wire framing for one packet
    // ---------------------------------------------------------------

    let (sequence, payload) = &sequences[0];

    let header = PacketHeader::new(
        PacketType::Data,
        0x1234_5678,
        sequence.value(),
        vtp_core::framing::Flags::default(),
        0,
        1,
        payload.len() as u16,
        0x01,
    );

    let packet = Packet::new(header, payload.clone()).expect("valid packet");

    let wire_bytes = packet.encode();

    println!("12. VTP framing");
    println!("    Packet type: {:?}", packet.header.packet_type);
    println!("    Sequence: {:?}", sequence);
    println!("    Payload: {:?}", payload);
    println!("    Wire size: {} bytes", wire_bytes.len());
    println!();

    let decoded = Packet::decode(&wire_bytes).expect("packet should decode");

    assert_eq!(decoded.header.packet_type, PacketType::Data);
    assert_eq!(decoded.payload, *payload);

    println!("    Packet encoded and decoded successfully.");
    println!();

    // ---------------------------------------------------------------
    // 13. Simulate out-of-order delivery
    // ---------------------------------------------------------------

    println!("13. Simulating out-of-order delivery");

    let (seq0, payload0) = &sequences[0];
    let (seq1, payload1) = &sequences[1];
    let (seq2, payload2) = &sequences[2];
    let (seq3, payload3) = &sequences[3];

    // Deliver sequence 1 before sequence 0.
    let result = receiver.receive(*seq1, payload1.clone());
    println!("    Receive {:?}: {:?}", seq1, result);

    // Deliver sequence 2 before sequence 0.
    let result = receiver.receive(*seq2, payload2.clone());
    println!("    Receive {:?}: {:?}", seq2, result);

    // Deliver sequence 3 before sequence 0.
    let result = receiver.receive(*seq3, payload3.clone());
    println!("    Receive {:?}: {:?}", seq3, result);

    assert_eq!(receiver.buffered_count(), 3);

    // Now deliver the missing first packet.
    let result = receiver.receive(*seq0, payload0.clone());
    println!("    Receive {:?}: {:?}", seq0, result);

    println!();

    assert_eq!(receiver.next_expected(), SequenceNumber::new(4));

    // ---------------------------------------------------------------
    // 14. Consume packets released from the reorder buffer
    // ---------------------------------------------------------------

    println!("14. Ordered delivery after gap recovery");

    let mut reconstructed = Vec::new();

    if let vtp_core::reliability::ReceiveResult::Delivered { payload, .. } = result {
        reconstructed.extend_from_slice(&payload);
    }

    while let Some((sequence, payload)) = receiver.take_delivered() {
        println!(
            "    Released {:?}: {:?}",
            sequence,
            String::from_utf8_lossy(&payload)
        );

        reconstructed.extend_from_slice(&payload);
    }

    println!();

    let expected = b"Hello from VoicePix VTP!".to_vec();

    assert_eq!(reconstructed, expected);

    println!(
        "    Reconstructed payload: {:?}",
        String::from_utf8_lossy(&reconstructed)
    );
    println!();

    // ---------------------------------------------------------------
    // 15. Acknowledge received data
    // ---------------------------------------------------------------

    let ack = receiver.ack();

    println!("15. Receiver ACK");
    println!("    {:?}", ack);
    println!();

    match ack {
        vtp_core::reliability::AckDecision::Ack(sequence) => {
            let ack_result = sender.acknowledge(sequence);

            println!("    Sender processes ACK {:?}", sequence);
            println!("    Result: {:?}", ack_result);
        }

        vtp_core::reliability::AckDecision::Nack(sequence) => {
            println!("    Receiver requests retransmission from {:?}", sequence);
        }
    }

    println!();

    // ---------------------------------------------------------------
    // 16. Final state
    // ---------------------------------------------------------------

    println!("=== Simulation completed successfully ===");
    println!();
    println!("Session:");
    println!("  Initiator: {:?}", initiator.state());
    println!("  Responder: {:?}", responder.state());
    println!();
    println!("Reliability:");
    println!("  Sender outstanding: {}", sender.outstanding_count());
    println!("  Receiver next expected: {:?}", receiver.next_expected());
    println!();
    println!("VTP framing, session management, reliability,");
    println!("out-of-order buffering, recovery and ordered delivery");
    println!("are all working together.");
}
