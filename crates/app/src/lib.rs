//! The egui app. A library so integration tests (`tests/`, egui_kittest) can drive the same `App`.

mod app;
mod gallery;
mod pixel;
pub mod theme;

pub use app::App;
