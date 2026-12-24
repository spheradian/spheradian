#![forbid(unsafe_code)]

//! Pure, hardware-independent core for **Spheradian**.
//!
//! Contains domain types, window placement on the flat desktop, galaxy/workspace modeling, deterministic focus history,
//! Planisphere 2D projection/layout, and universal search indexing. This crate has
//! zero dependencies on `wgpu`, Wayland, filesystems, or networking.

pub mod desktop;
pub mod domain;
pub mod focus;
pub mod galaxy;
pub mod planisphere;
pub mod search;
pub mod title;
