//! VTP session management.
//!
//! Implements the protocol state machine defined by RFC-0003.

pub mod event;
pub mod state;

pub use event::SessionEvent;
pub use state::{SessionAction, SessionMachine, SessionRole, SessionState, Transition};

#[cfg(test)]
mod tests;
