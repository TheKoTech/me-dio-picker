//! UI-free core of me-dio-picker: everything that does not draw pixels.
//! The egui app (`crates/app`) and future frontends (Android) sit on top of it.
//! Why the split: docs/DECISIONS.md, "GUI stack is egui + eframe".

pub mod clipboard;
pub mod config;
pub mod edit;
pub mod import;
pub mod index;
pub mod library;
pub mod media;
pub mod preview;
pub mod search;
