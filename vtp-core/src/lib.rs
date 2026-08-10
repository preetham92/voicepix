//! VoicePix Transport Protocol core library.
//!
//! This crate contains the platform-independent VTP implementation.
//!
//! The core MUST NOT depend on Android, audio/PHY implementations,
//! or the simulator. See PROJECT_BLUEPRINT.md §2.6.

pub mod framing;
pub mod reliability;
pub mod session;
