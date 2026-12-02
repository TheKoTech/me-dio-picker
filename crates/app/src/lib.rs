//! The egui app. A library so integration tests (`tests/`, egui_kittest) can drive the same `App`.

mod add;
mod anim;
mod app;
mod editor;
mod galleries;
mod gallery;
mod header;
mod pixel;
pub mod service;
mod settings;
mod suggest;
pub mod theme;

pub use app::{App, Launch};
