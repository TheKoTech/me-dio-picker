//! The egui app. A library so integration tests (`tests/`, egui_kittest) can drive the same `App`.

mod add;
mod anim;
mod app;
mod editor;
mod galleries;
mod gallery;
mod header;
mod pixel;
mod settings;
pub mod theme;

pub use app::{App, Launch};
