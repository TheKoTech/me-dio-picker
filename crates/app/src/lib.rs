//! The egui app. A library so integration tests (`tests/`, egui_kittest) can drive the same `App`.

mod app;
pub mod theme;

pub use app::App;
