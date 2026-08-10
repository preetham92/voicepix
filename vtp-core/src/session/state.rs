//! VTP session state machine.
//!
//! This module contains the protocol state itself. It deliberately does
//! not perform packet encoding/decoding.
//!
//! The state machine implements the session-management requirements from
//! RFC-0003, including deterministic handshake-glare resolution.

use super::event::SessionEvent;

/// VTP session states.
///
/// These states follow the lifecycle defined by RFC-0003.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionState {
    /// No VTP session exists.
    Idle,

    /// Initiator is transmitting SYNC.
    SyncTx,

    /// Initiator has sent SESSION_INIT and awaits SESSION_ACK.
    HandshakeWait,

    /// Responder detected SYNC.
    SyncDetected,

    /// Responder is sending the handshake response.
    HandshakeRespond,

    /// Capability negotiation is in progress.
    Negotiating,

    /// Responder is participating in capability negotiation.
    NegotiatingRespond,

    /// Data transfer is active.
    TransferActive,

    /// Session termination is in progress.
    Terminating,

    /// Session closed normally.
    Closed,

    /// Session failed and cannot continue.
    Failed,
}

impl SessionState {
    /// Returns true when this is a terminal state.
    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Closed | Self::Failed)
    }
}

/// Role of the local endpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionRole {
    Initiator,
    Responder,
}

/// Actions produced by the session state machine.
///
/// The session layer reports what should happen; a higher layer is
/// responsible for constructing and transmitting actual wire packets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionAction {
    /// Transmit a SYNC packet.
    SendSync,

    /// Transmit SESSION_INIT using the machine's local nonce.
    SendSessionInit,

    /// Transmit SESSION_ACK.
    SendSessionAck,

    /// Transmit CAPS.
    SendCaps,

    /// Transmit CAPS_ACK.
    SendCapsAck,

    /// Begin data transfer.
    BeginTransfer,

    /// Transfer the half-duplex floor to the peer.
    YieldTurn,

    /// Transmit FIN.
    SendFin,

    /// Transmit FIN_ACK.
    SendFinAck,

    /// Transmit RST.
    SendRst,

    /// Restart the relevant protocol timer.
    RestartTimer,

    /// Close the session successfully.
    Close,

    /// Mark the session as failed.
    Fail,
}

/// Result of processing a session event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transition {
    pub previous: SessionState,
    pub current: SessionState,
    pub actions: Vec<SessionAction>,
}

impl Transition {
    pub fn new(previous: SessionState, current: SessionState, actions: Vec<SessionAction>) -> Self {
        Self {
            previous,
            current,
            actions,
        }
    }
}

/// VTP session state machine.
///
/// `local_nonce` participates in handshake-glare resolution.
///
/// `endpoint_id` is the deterministic secondary tie-break used only if
/// both handshake nonces are equal. In a deployed implementation this
/// should correspond to a stable per-endpoint identifier.
///
/// The state machine itself does not generate random numbers or perform
/// cryptographic operations. The caller supplies the nonce.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionMachine {
    state: SessionState,
    role: SessionRole,
    local_nonce: u64,
    endpoint_id: u64,
    peer_nonce: Option<u64>,
}

impl SessionMachine {
    /// Create a new session machine.
    ///
    /// `local_nonce` must be freshly generated for the handshake attempt.
    ///
    /// `endpoint_id` provides the deterministic secondary tie-break if
    /// both endpoints happen to generate the same nonce.
    pub const fn new(role: SessionRole, local_nonce: u64, endpoint_id: u64) -> Self {
        Self {
            state: SessionState::Idle,
            role,
            local_nonce,
            endpoint_id,
            peer_nonce: None,
        }
    }

    /// Return the current state.
    pub const fn state(&self) -> SessionState {
        self.state
    }

    /// Return the endpoint role.
    pub const fn role(&self) -> SessionRole {
        self.role
    }

    /// Return the local handshake nonce.
    pub const fn local_nonce(&self) -> u64 {
        self.local_nonce
    }

    /// Return the endpoint tie-break identifier.
    pub const fn endpoint_id(&self) -> u64 {
        self.endpoint_id
    }

    /// Return the peer's handshake nonce if one has been observed.
    pub const fn peer_nonce(&self) -> Option<u64> {
        self.peer_nonce
    }

    /// Determine whether the local endpoint wins an initiation glare.
    ///
    /// The larger nonce wins.
    ///
    /// If both nonces are equal, the larger endpoint ID wins.
    ///
    /// If both values are equal, the endpoint identities are not
    /// sufficiently unique to provide a deterministic distributed
    /// tie-break, so the caller must treat the configuration as invalid.
    // fn local_wins_glare(&self, peer_nonce: u64) -> Option<bool> {
    //     if self.local_nonce > peer_nonce {
    //         Some(true)
    //     } else if self.local_nonce < peer_nonce {
    //         Some(false)
    //     } else if self.endpoint_id > 0 && self.endpoint_id > self.endpoint_id {
    //         // This branch can never be reached and intentionally exists
    //         // nowhere in the actual comparison logic.
    //         //
    //         // Equal nonces require comparison against the peer endpoint
    //         // identifier, which is handled by `glare_winner` below.
    //         None
    //     } else {
    //         None
    //     }
    // }

    /// Resolve simultaneous initiation.
    ///
    /// The primary comparison is the handshake nonce.
    /// The secondary comparison is the endpoint identifier.
    ///
    /// `peer_endpoint_id` is supplied by the event when available.
    pub fn glare_winner(&self, peer_nonce: u64, peer_endpoint_id: u64) -> Option<bool> {
        match self.local_nonce.cmp(&peer_nonce) {
            core::cmp::Ordering::Greater => Some(true),
            core::cmp::Ordering::Less => Some(false),
            core::cmp::Ordering::Equal => match self.endpoint_id.cmp(&peer_endpoint_id) {
                core::cmp::Ordering::Greater => Some(true),
                core::cmp::Ordering::Less => Some(false),
                core::cmp::Ordering::Equal => None,
            },
        }
    }

    /// Process one protocol event.
    ///
    /// This is intentionally deterministic: the same state + event must
    /// always produce the same transition.
    pub fn handle_event(&mut self, event: SessionEvent) -> Transition {
        let previous = self.state;

        // Terminal states are immutable.
        //
        // No event may move a session out of Closed or Failed.
        if self.state.is_terminal() {
            return Transition::new(self.state, self.state, Vec::new());
        }

        let (next, actions) = match (self.state, event) {
            // ---------------------------------------------------------
            // Initiator setup
            // ---------------------------------------------------------
            (SessionState::Idle, SessionEvent::StartTransfer)
                if self.role == SessionRole::Initiator =>
            {
                (
                    SessionState::SyncTx,
                    vec![SessionAction::SendSync, SessionAction::RestartTimer],
                )
            }

            // ---------------------------------------------------------
            // Responder detects incoming SYNC
            // ---------------------------------------------------------
            (SessionState::Idle, SessionEvent::ReceivedSync)
                if self.role == SessionRole::Responder =>
            {
                (
                    SessionState::SyncDetected,
                    vec![SessionAction::RestartTimer],
                )
            }

            (SessionState::SyncDetected, SessionEvent::ReceivedSessionInit { nonce })
                if self.role == SessionRole::Responder =>
            {
                self.peer_nonce = Some(nonce);

                (
                    SessionState::HandshakeRespond,
                    vec![SessionAction::SendSessionAck, SessionAction::RestartTimer],
                )
            }

            // ---------------------------------------------------------
            // Handshake glare
            //
            // Both endpoints can independently begin a transfer.
            // If an endpoint is already in SyncTx and receives the
            // peer's SESSION_INIT, both endpoints have initiated.
            //
            // The larger nonce wins the initiator role.
            //
            // For this state-machine layer, the peer endpoint ID is not
            // carried by the current SessionEvent. Therefore equal
            // nonces are treated as a protocol failure here rather than
            // guessing. A later wire-level handshake extension can carry
            // the endpoint tie-break ID explicitly.
            // ---------------------------------------------------------
            (SessionState::SyncTx, SessionEvent::ReceivedSessionInit { nonce })
                if self.role == SessionRole::Initiator =>
            {
                self.peer_nonce = Some(nonce);

                match self.local_nonce.cmp(&nonce) {
                    core::cmp::Ordering::Greater => (
                        SessionState::HandshakeWait,
                        vec![SessionAction::SendSessionInit, SessionAction::RestartTimer],
                    ),

                    core::cmp::Ordering::Less => (
                        SessionState::HandshakeRespond,
                        vec![SessionAction::SendSessionAck, SessionAction::RestartTimer],
                    ),

                    core::cmp::Ordering::Equal => (
                        SessionState::Failed,
                        vec![SessionAction::SendRst, SessionAction::Fail],
                    ),
                }
            }

            // ---------------------------------------------------------
            // Initiator handshake
            // ---------------------------------------------------------
            (SessionState::SyncTx, SessionEvent::Timeout)
                if self.role == SessionRole::Initiator =>
            {
                (
                    SessionState::HandshakeWait,
                    vec![SessionAction::SendSessionInit, SessionAction::RestartTimer],
                )
            }

            (SessionState::HandshakeWait, SessionEvent::ReceivedSessionAck)
                if self.role == SessionRole::Initiator =>
            {
                (
                    SessionState::Negotiating,
                    vec![SessionAction::SendCaps, SessionAction::RestartTimer],
                )
            }

            // ---------------------------------------------------------
            // Responder handshake
            // ---------------------------------------------------------
            (SessionState::HandshakeRespond, SessionEvent::ReceivedCaps)
                if self.role == SessionRole::Responder =>
            {
                (
                    SessionState::NegotiatingRespond,
                    vec![SessionAction::SendCapsAck, SessionAction::RestartTimer],
                )
            }

            // A glare loser becomes the responder even though the
            // endpoint was originally configured as an initiator.
            //
            // The session role itself remains the original application
            // role; this state transition represents the resolved
            // protocol role for this session.
            (SessionState::HandshakeRespond, SessionEvent::ReceivedCapsAck) => (
                SessionState::TransferActive,
                vec![SessionAction::BeginTransfer, SessionAction::RestartTimer],
            ),

            // ---------------------------------------------------------
            // Capability negotiation
            // ---------------------------------------------------------
            (SessionState::Negotiating, SessionEvent::ReceivedCapsAck)
                if self.role == SessionRole::Initiator =>
            {
                (
                    SessionState::TransferActive,
                    vec![SessionAction::BeginTransfer, SessionAction::RestartTimer],
                )
            }

            (SessionState::NegotiatingRespond, SessionEvent::ReceivedCapsAck)
                if self.role == SessionRole::Responder =>
            {
                (
                    SessionState::TransferActive,
                    vec![SessionAction::BeginTransfer, SessionAction::RestartTimer],
                )
            }

            // ---------------------------------------------------------
            // Transfer
            // ---------------------------------------------------------
            (SessionState::TransferActive, SessionEvent::Close) => (
                SessionState::Terminating,
                vec![SessionAction::SendFin, SessionAction::RestartTimer],
            ),

            (SessionState::TransferActive, SessionEvent::ReceivedFin) => (
                SessionState::Terminating,
                vec![SessionAction::SendFinAck, SessionAction::RestartTimer],
            ),

            // ---------------------------------------------------------
            // Normal termination
            // ---------------------------------------------------------
            (SessionState::Terminating, SessionEvent::ReceivedFinAck) => {
                (SessionState::Closed, vec![SessionAction::Close])
            }

            // Symmetric close:
            // both endpoints sent FIN, so receiving FIN while terminating
            // is sufficient to close the session.
            (SessionState::Terminating, SessionEvent::ReceivedFin) => (
                SessionState::Closed,
                vec![SessionAction::SendFinAck, SessionAction::Close],
            ),

            // ---------------------------------------------------------
            // Reset
            // ---------------------------------------------------------
            (_, SessionEvent::ReceivedRst) => (SessionState::Failed, vec![SessionAction::Fail]),

            // ---------------------------------------------------------
            // Timeout
            // ---------------------------------------------------------
            //
            // Every non-terminal state has a bounded lifetime.
            // The reliability layer will later replace this generic
            // behavior with state-specific retransmission/backoff logic.
            (_, SessionEvent::Timeout) => (
                SessionState::Failed,
                vec![SessionAction::SendRst, SessionAction::Fail],
            ),

            // ---------------------------------------------------------
            // Invalid events
            // ---------------------------------------------------------
            //
            // Default rule from RFC-0003:
            // invalid events do not advance the state.
            (state, _) => (state, Vec::new()),
        };

        self.state = next;

        Transition::new(previous, next, actions)
    }
}
