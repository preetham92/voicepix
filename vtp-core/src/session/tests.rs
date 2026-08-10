use super::*;

const INITIATOR_NONCE: u64 = 0x1111_2222_3333_4444;
const RESPONDER_NONCE: u64 = 0xAAAA_BBBB_CCCC_DDDD;

const INITIATOR_ID: u64 = 1;
const RESPONDER_ID: u64 = 2;

#[test]
fn initiator_starts_in_idle() {
    let machine = SessionMachine::new(SessionRole::Initiator, INITIATOR_NONCE, INITIATOR_ID);

    assert_eq!(machine.state(), SessionState::Idle);
    assert_eq!(machine.role(), SessionRole::Initiator);
    assert_eq!(machine.local_nonce(), INITIATOR_NONCE);
    assert_eq!(machine.endpoint_id(), INITIATOR_ID);
}

#[test]
fn responder_starts_in_idle() {
    let machine = SessionMachine::new(SessionRole::Responder, RESPONDER_NONCE, RESPONDER_ID);

    assert_eq!(machine.state(), SessionState::Idle);
    assert_eq!(machine.role(), SessionRole::Responder);
}

#[test]
fn initiator_start_transfer_enters_sync_tx() {
    let mut machine = SessionMachine::new(SessionRole::Initiator, INITIATOR_NONCE, INITIATOR_ID);

    let transition = machine.handle_event(SessionEvent::StartTransfer);

    assert_eq!(transition.previous, SessionState::Idle);
    assert_eq!(transition.current, SessionState::SyncTx);

    assert!(transition.actions.contains(&SessionAction::SendSync));
    assert!(transition.actions.contains(&SessionAction::RestartTimer));
}

#[test]
fn responder_sync_enters_sync_detected() {
    let mut machine = SessionMachine::new(SessionRole::Responder, RESPONDER_NONCE, RESPONDER_ID);

    let transition = machine.handle_event(SessionEvent::ReceivedSync);

    assert_eq!(transition.current, SessionState::SyncDetected);
    assert!(transition.actions.contains(&SessionAction::RestartTimer));
}

#[test]
fn responder_session_init_sends_ack() {
    let mut machine = SessionMachine::new(SessionRole::Responder, RESPONDER_NONCE, RESPONDER_ID);

    machine.handle_event(SessionEvent::ReceivedSync);

    let transition = machine.handle_event(SessionEvent::ReceivedSessionInit {
        nonce: INITIATOR_NONCE,
    });

    assert_eq!(transition.current, SessionState::HandshakeRespond);

    assert_eq!(machine.peer_nonce(), Some(INITIATOR_NONCE));

    assert!(transition.actions.contains(&SessionAction::SendSessionAck));

    assert!(transition.actions.contains(&SessionAction::RestartTimer));
}

#[test]
fn initiator_session_ack_enters_negotiating() {
    let mut machine = SessionMachine::new(SessionRole::Initiator, INITIATOR_NONCE, INITIATOR_ID);

    machine.handle_event(SessionEvent::StartTransfer);

    // First timeout completes SYNC phase and causes SESSION_INIT
    // transmission.
    machine.handle_event(SessionEvent::Timeout);

    let transition = machine.handle_event(SessionEvent::ReceivedSessionAck);

    assert_eq!(transition.current, SessionState::Negotiating);

    assert!(transition.actions.contains(&SessionAction::SendCaps));

    assert!(transition.actions.contains(&SessionAction::RestartTimer));
}

#[test]
fn glare_local_higher_nonce_keeps_initiator_role() {
    let local_nonce = 100;
    let peer_nonce = 50;

    let mut machine = SessionMachine::new(SessionRole::Initiator, local_nonce, INITIATOR_ID);

    machine.handle_event(SessionEvent::StartTransfer);

    let transition = machine.handle_event(SessionEvent::ReceivedSessionInit { nonce: peer_nonce });

    assert_eq!(transition.current, SessionState::HandshakeWait);

    assert_eq!(machine.peer_nonce(), Some(peer_nonce));

    assert!(transition.actions.contains(&SessionAction::SendSessionInit));

    assert!(transition.actions.contains(&SessionAction::RestartTimer));
}

#[test]
fn glare_peer_higher_nonce_wins() {
    let local_nonce = 50;
    let peer_nonce = 100;

    let mut machine = SessionMachine::new(SessionRole::Initiator, local_nonce, INITIATOR_ID);

    machine.handle_event(SessionEvent::StartTransfer);

    let transition = machine.handle_event(SessionEvent::ReceivedSessionInit { nonce: peer_nonce });

    assert_eq!(transition.current, SessionState::HandshakeRespond);

    assert_eq!(machine.peer_nonce(), Some(peer_nonce));

    assert!(transition.actions.contains(&SessionAction::SendSessionAck));

    assert!(transition.actions.contains(&SessionAction::RestartTimer));
}

#[test]
fn glare_equal_nonce_fails_cleanly() {
    let nonce = 12345;

    let mut machine = SessionMachine::new(SessionRole::Initiator, nonce, INITIATOR_ID);

    machine.handle_event(SessionEvent::StartTransfer);

    let transition = machine.handle_event(SessionEvent::ReceivedSessionInit { nonce });

    assert_eq!(transition.current, SessionState::Failed);

    assert!(transition.actions.contains(&SessionAction::SendRst));

    assert!(transition.actions.contains(&SessionAction::Fail));
}

#[test]
fn rst_moves_active_session_to_failed() {
    let mut machine = SessionMachine::new(SessionRole::Initiator, INITIATOR_NONCE, INITIATOR_ID);

    machine.handle_event(SessionEvent::StartTransfer);
    machine.handle_event(SessionEvent::Timeout);
    machine.handle_event(SessionEvent::ReceivedSessionAck);
    machine.handle_event(SessionEvent::ReceivedCapsAck);

    assert_eq!(machine.state(), SessionState::TransferActive);

    let transition = machine.handle_event(SessionEvent::ReceivedRst);

    assert_eq!(transition.current, SessionState::Failed);

    assert!(transition.actions.contains(&SessionAction::Fail));
}

#[test]
fn close_enters_terminating() {
    let mut machine = SessionMachine::new(SessionRole::Initiator, INITIATOR_NONCE, INITIATOR_ID);

    machine.handle_event(SessionEvent::StartTransfer);
    machine.handle_event(SessionEvent::Timeout);
    machine.handle_event(SessionEvent::ReceivedSessionAck);
    machine.handle_event(SessionEvent::ReceivedCapsAck);

    let transition = machine.handle_event(SessionEvent::Close);

    assert_eq!(transition.current, SessionState::Terminating);

    assert!(transition.actions.contains(&SessionAction::SendFin));

    assert!(transition.actions.contains(&SessionAction::RestartTimer));
}

#[test]
fn fin_ack_closes_session() {
    let mut machine = SessionMachine::new(SessionRole::Initiator, INITIATOR_NONCE, INITIATOR_ID);

    machine.handle_event(SessionEvent::StartTransfer);
    machine.handle_event(SessionEvent::Timeout);
    machine.handle_event(SessionEvent::ReceivedSessionAck);
    machine.handle_event(SessionEvent::ReceivedCapsAck);
    machine.handle_event(SessionEvent::Close);

    let transition = machine.handle_event(SessionEvent::ReceivedFinAck);

    assert_eq!(transition.current, SessionState::Closed);

    assert!(transition.actions.contains(&SessionAction::Close));
}

#[test]
fn symmetric_fin_closes_session() {
    let mut machine = SessionMachine::new(SessionRole::Initiator, INITIATOR_NONCE, INITIATOR_ID);

    machine.handle_event(SessionEvent::StartTransfer);
    machine.handle_event(SessionEvent::Timeout);
    machine.handle_event(SessionEvent::ReceivedSessionAck);
    machine.handle_event(SessionEvent::ReceivedCapsAck);
    machine.handle_event(SessionEvent::Close);

    let transition = machine.handle_event(SessionEvent::ReceivedFin);

    assert_eq!(transition.current, SessionState::Closed);

    assert!(transition.actions.contains(&SessionAction::SendFinAck));

    assert!(transition.actions.contains(&SessionAction::Close));
}

#[test]
fn terminal_state_does_not_change() {
    let mut machine = SessionMachine::new(SessionRole::Initiator, INITIATOR_NONCE, INITIATOR_ID);

    machine.handle_event(SessionEvent::StartTransfer);

    // First timeout:
    // SyncTx -> HandshakeWait
    //
    // This is NOT a failure. It represents the transition from the
    // SYNC phase to the SESSION_INIT handshake phase.
    machine.handle_event(SessionEvent::Timeout);

    assert_eq!(machine.state(), SessionState::HandshakeWait);

    // Second timeout:
    // SESSION_ACK was not received, so the handshake fails.
    machine.handle_event(SessionEvent::Timeout);

    assert_eq!(machine.state(), SessionState::Failed);

    // Once Failed, the state is terminal and cannot be changed.
    let transition = machine.handle_event(SessionEvent::StartTransfer);

    assert_eq!(transition.previous, SessionState::Failed);

    assert_eq!(transition.current, SessionState::Failed);

    assert!(transition.actions.is_empty());
}

#[test]
fn invalid_event_does_not_advance_state() {
    let mut machine = SessionMachine::new(SessionRole::Initiator, INITIATOR_NONCE, INITIATOR_ID);

    let transition = machine.handle_event(SessionEvent::ReceivedCaps);

    assert_eq!(transition.previous, SessionState::Idle);

    assert_eq!(transition.current, SessionState::Idle);

    assert!(transition.actions.is_empty());
}
