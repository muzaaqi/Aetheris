//! Aetheris Daemon Library
//!
//! Core modules for IPC protocol, error handling, configuration,
//! and server orchestration.

pub mod adapters;
pub mod config;
pub mod context;
pub mod diff;
pub mod error;
pub mod hyprland;
pub mod interception;
pub mod mcp;
pub mod protocol;
pub mod server;
pub mod session;
pub mod transcript;
