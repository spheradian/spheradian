#![forbid(unsafe_code)]

//! Pure, hardware-independent core for **Spheradian**.
//!
//! Contains the identifiers, window placement on the desktop, workspaces, deterministic focus
//! history, safe titles, and the search index. This crate has no dependencies: it knows nothing
//! of the renderer, Wayland, files or the network.

pub mod desktop;
pub mod domain;
pub mod focus;
pub mod search;
pub mod title;
pub mod workspace;
