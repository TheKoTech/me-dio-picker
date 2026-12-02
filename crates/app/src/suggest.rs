//! The tag suggestion list under a text input, shared by the editor's Tags input and the gallery
//! search box. Arrows pick, Enter or Tab accept the picked one, a click accepts, Esc closes the
//! list until the text changes. Spec: docs/spec/editor.md (Tag suggestions),
//! docs/spec/gallery.md#tag-suggestions. What gets suggested: `mdp_core::search::suggest`.

use crate::{pixel, theme};
use eframe::egui::{self, Align2, Id, Key, Modifiers, Rect, Sense, pos2, vec2};

pub const MAX: usize = 8;
/// Height of one row in the list.
const ROW: f32 = 11.0;

#[derive(Default)]
pub struct Suggestions {
    /// Picked with the arrow keys.
    picked: Option<usize>,
    /// Esc closed the list; it returns when the text changes.
    hidden: bool,
}

impl Suggestions {
    /// The input's text changed: the list returns, with nothing picked.
    pub fn changed(&mut self) {
        self.hidden = false;
        self.picked = None;
    }

    pub fn hidden(&self) -> bool {
        self.hidden
    }

    /// Keys for the open `list`, before the input sees them: Esc closes the list, arrows pick,
    /// Enter or Tab accept the picked one. Returns the accepted suggestion.
    pub fn keys<'a>(&mut self, ctx: &egui::Context, list: &'a [String]) -> Option<&'a str> {
        if list.is_empty() {
            self.picked = None;
            return None;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.hidden = true;
            self.picked = None;
            return None;
        }
        let last = list.len() - 1;
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown)) {
            self.picked = Some(self.picked.map_or(0, |p| (p + 1).min(last)));
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowUp)) {
            self.picked = self.picked.and_then(|p| p.checked_sub(1));
        }
        let p = self.picked.filter(|&p| p <= last)?;
        let accept = ctx.input_mut(|i| {
            i.consume_key(Modifiers::NONE, Key::Enter) || i.consume_key(Modifiers::NONE, Key::Tab)
        });
        accept.then(|| {
            self.picked = None;
            list[p].as_str()
        })
    }

    /// Draw `list` under the `input` rect; `id` is the input's. Returns a clicked suggestion.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        id: Id,
        input: Rect,
        list: &[String],
    ) -> Option<String> {
        let frame = Rect::from_min_size(
            pos2(input.min.x - 6.0, input.max.y + 4.0),
            vec2(input.width() + 12.0, ROW * list.len() as f32 + 4.0),
        );
        let mut clicked = None;
        egui::Area::new(id.with("suggestions"))
            .order(egui::Order::Foreground)
            .fixed_pos(frame.min)
            .show(ctx, |ui| {
                let p = ui.painter();
                pixel::stepped_fill(p, frame, 2.0, theme::BG);
                pixel::stepped_frame(p, frame, 2.0, theme::ACCENT);
                for (n, tag) in list.iter().enumerate() {
                    let rect = Rect::from_min_size(
                        frame.min + vec2(2.0, 2.0 + ROW * n as f32),
                        vec2(frame.width() - 4.0, ROW),
                    );
                    let resp = ui.interact(rect, id.with(n), Sense::CLICK);
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ListItem, true, tag));
                    let hot = resp.hovered() || self.picked == Some(n);
                    if hot {
                        ui.painter().rect_filled(rect, 0.0, theme::ACCENT);
                    }
                    let color = if hot { theme::BG } else { theme::ACCENT };
                    ui.painter().text(
                        pos2(rect.min.x + 4.0, pixel::text_top(rect, theme::M)),
                        Align2::LEFT_TOP,
                        tag,
                        theme::font(theme::M),
                        color,
                    );
                    if resp.clicked() {
                        clicked = Some(tag.clone());
                    }
                }
            });
        if clicked.is_some() {
            self.picked = None;
        }
        clicked
    }
}
