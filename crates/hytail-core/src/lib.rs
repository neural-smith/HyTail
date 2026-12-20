//! Shared HyTail logic: invitations, port handling, preset detection and,
//! on desktop, the embedded Tailcat bridge and the CLI front end.
//!
//! The embedded helper is a desktop build: on Android the bridge is reached
//! through the Java foreground service and the gomobile AAR.
#[cfg(not(target_os = "android"))]
pub mod bridge;
#[cfg(not(target_os = "android"))]
pub mod cli;
pub mod generic;
pub mod invite;
pub mod join_detect;
pub mod model;
pub mod ports;
